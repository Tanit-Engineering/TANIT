//! GPU renderer for textured imported mesh bodies (e.g. glTF/GLB with embedded `baseColorTexture`).
//!
//! Draws lit textured triangles directly over the body's opaque flat triangles using the
//! viewport's exact reversed-depth `view_proj` matrix (`gpu_view_proj_turned`), keeping edges,
//! selection highlights, picking, and decals intact.

use std::collections::HashMap;
use std::sync::Arc;

use wgpu::util::DeviceExt;

/// A textured imported mesh body ready to synchronize to the GPU.
#[derive(Clone)]
pub struct GpuTexturedMesh {
    /// Stable per-body identifier (e.g. hash of body name).
    pub id: u64,
    /// Changes when geometry or texture pixels change (triggers GPU re-upload).
    pub version: u64,
    pub width: u32,
    pub height: u32,
    /// Straight RGBA8 pixels (`width * height * 4`).
    pub rgba: Arc<[u8]>,
    /// Linear RGBA base colour factor.
    pub base_color: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    pub alpha_blend: bool,
    /// Column-major world transform placing local-frame positions/normals in CAD world mm.
    pub model: [[f32; 4]; 4],
    /// Local-frame vertex positions (`x, y, z` per vertex, mm).
    pub positions: Arc<[f32]>,
    /// Local-frame vertex normals (`nx, ny, nz` per vertex). Empty when absent.
    pub normals: Arc<[f32]>,
    /// Per-vertex UVs (`u, v` per vertex).
    pub uvs: Arc<[f32]>,
    /// Triangle indices (three per triangle).
    pub indices: Arc<[u32]>,
}

const SHADER: &str = r#"
struct Globals {
    vp: mat4x4<f32>,
    back: vec4<f32>,    // xyz = unit direction toward eye, w = srgb_output (1.0 when target is non-sRGB)
};

struct Material {
    model: mat4x4<f32>,
    base_color: vec4<f32>,
    pbr: vec4<f32>,     // x = metallic, y = roughness, z = alpha_blend, w = unused
};

@group(0) @binding(0) var<uniform> g: Globals;
@group(1) @binding(0) var<uniform> m: Material;
@group(1) @binding(1) var base_tex: texture_2d<f32>;
@group(1) @binding(2) var base_smp: sampler;

struct VertIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

struct VertOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_n: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

fn safe_unit(v: vec3<f32>) -> vec3<f32> {
    let l = length(v);
    if (l < 1e-6) {
        return vec3<f32>(0.0, 0.0, 1.0);
    }
    return v / l;
}

fn srgb_decode(c: vec3<f32>) -> vec3<f32> {
    let clamped = max(c, vec3<f32>(0.0));
    return select(
        clamped / 12.92,
        pow((clamped + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4)),
        clamped > vec3<f32>(0.04045)
    );
}

fn srgb_encode(c: vec3<f32>) -> vec3<f32> {
    let clamped = max(c, vec3<f32>(0.0));
    return select(
        clamped * 12.92,
        1.055 * pow(clamped, vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055),
        clamped > vec3<f32>(0.0031308)
    );
}

@vertex
fn vs_tex_mesh(v: VertIn) -> VertOut {
    var o: VertOut;
    let wp = m.model * vec4<f32>(v.pos, 1.0);
    o.clip_pos = g.vp * wp;
    o.world_pos = wp.xyz;
    o.world_n = (m.model * vec4<f32>(v.normal, 0.0)).xyz;
    o.uv = v.uv;
    return o;
}

@fragment
fn fs_tex_mesh(i: VertOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let s = textureSample(base_tex, base_smp, i.uv);
    let albedo = m.base_color.xyz * srgb_decode(s.xyz);
    let alpha = m.base_color.w * s.w;
    if (alpha < 0.01) {
        discard;
    }

    // Use smooth vertex normal when valid; fall back to geometric face normal from derivatives.
    let n_len = length(i.world_n);
    var n_raw = vec3<f32>(0.0, 0.0, 1.0);
    if (n_len > 1e-4) {
        n_raw = i.world_n / n_len;
    } else {
        n_raw = safe_unit(cross(dpdx(i.world_pos), dpdy(i.world_pos)));
    }
    let n = select(-n_raw, n_raw, front);
    let v = safe_unit(g.back.xyz);
    let metallic = clamp(m.pbr.x, 0.0, 1.0);
    let roughness = clamp(m.pbr.y, 0.08, 1.0);

    // Blender-like neutral studio hemisphere environment for diffuse bounce & metal reflection.
    let r_dir = reflect(-v, n);
    let hemi_n = 0.5 + 0.5 * n.z;
    let hemi_r = 0.5 + 0.5 * r_dir.z;
    let env_diffuse = mix(vec3<f32>(0.28, 0.29, 0.31), vec3<f32>(0.68, 0.72, 0.78), hemi_n);
    let horizon = exp(-abs(r_dir.z) * 4.0) * 0.28;
    let env_spec = mix(vec3<f32>(0.22, 0.23, 0.25), vec3<f32>(0.85, 0.89, 0.95), hemi_r) + vec3<f32>(horizon);

    // Key, fill, and soft rim lights relative to the camera.
    let l_key = safe_unit(v + vec3<f32>(0.40, 0.30, 0.65));
    let l_fill = safe_unit(vec3<f32>(-0.65, -0.45, 0.35));
    let key = max(dot(n, l_key), 0.0);
    let fill = max(dot(n, l_fill), 0.0);

    let ndv = max(dot(n, v), 0.0);
    let f0 = mix(vec3<f32>(0.04), albedo, metallic);
    let fresnel = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - ndv, 5.0);

    let diffuse = albedo * (1.0 - metallic) * (env_diffuse * 0.85 + key * 0.75 + fill * 0.28);

    let h = safe_unit(l_key + v);
    let ndh = max(dot(n, h), 0.0);
    let a = roughness * roughness;
    let a2 = a * a;
    let denom = (ndh * ndh) * (a2 - 1.0) + 1.0;
    let spec_d = a2 / max(3.14159265 * denom * denom, 1e-5);
    let spec_direct = fresnel * min(spec_d * 0.25, 2.5) * key;
    let spec_env = fresnel * env_spec * (1.0 - roughness * 0.55) * mix(0.35, 1.0, metallic);

    var col = diffuse + spec_direct + spec_env;
    // Gentle filmic shoulder to preserve highlights on bright surfaces without darkening midtones.
    col = col / (vec3<f32>(1.0) + col * 0.14);

    if (g.back.w > 0.5) {
        return vec4<f32>(srgb_encode(col), alpha);
    }
    return vec4<f32>(col, alpha);
}
"#;

/// Size in bytes of one interleaved vertex: pos(3) + normal(3) + uv(2) = 8 f32 = 32 bytes.
const VERT_STRIDE: u64 = 32;
/// Size in bytes of Material uniform: mat4(64) + base_color(16) + pbr(16) = 96 bytes.
const MAT_UNIFORM_BYTES: usize = 96;
/// Size in bytes of Globals uniform: mat4(64) + back(16) = 80 bytes.
const GLOBALS_BYTES: usize = 80;

struct MeshEntry {
    version: u64,
    alpha_blend: bool,
    model: [[f32; 4]; 4],
    base_color: [f32; 4],
    metallic: f32,
    roughness: f32,
    mat_buf: wgpu::Buffer,
    vbuf: wgpu::Buffer,
    ibuf: wgpu::Buffer,
    index_count: u32,
    bind: wgpu::BindGroup,
}

fn mat_uniform_bytes(model: [[f32; 4]; 4], base_color: [f32; 4], metallic: f32, roughness: f32, alpha_blend: bool) -> [u8; MAT_UNIFORM_BYTES] {
    let mut out = [0u8; MAT_UNIFORM_BYTES];
    let mut off = 0usize;
    for col in model {
        for v in col {
            out[off..off + 4].copy_from_slice(&v.to_le_bytes());
            off += 4;
        }
    }
    for v in base_color {
        out[off..off + 4].copy_from_slice(&v.to_le_bytes());
        off += 4;
    }
    let pbr = [metallic, roughness, if alpha_blend { 1.0 } else { 0.0 }, 0.0f32];
    for v in pbr {
        out[off..off + 4].copy_from_slice(&v.to_le_bytes());
        off += 4;
    }
    out
}

fn build_vertices(m: &GpuTexturedMesh) -> Option<(Vec<u8>, u32)> {
    let vcount = m.positions.len() / 3;
    if vcount == 0 || m.indices.is_empty() || m.uvs.len() < vcount.saturating_mul(2) {
        return None;
    }
    let icount = u32::try_from(m.indices.len()).ok()?;
    let byte_len = vcount.checked_mul(VERT_STRIDE as usize)?;
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(byte_len).ok()?;
    let has_normals = m.normals.len() >= vcount.saturating_mul(3);
    for i in 0..vcount {
        let p = &m.positions[i * 3..i * 3 + 3];
        let n = if has_normals { &m.normals[i * 3..i * 3 + 3] } else { &[0.0f32, 0.0, 1.0] };
        let uv = &m.uvs[i * 2..i * 2 + 2];
        for v in p.iter().chain(n).chain(uv) {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
    }
    Some((bytes, icount))
}

fn texture_bytes_fit(w: u32, h: u32, bytes: usize, limit: u32) -> bool {
    w != 0 && h != 0 && w <= limit && h <= limit && (w as usize).checked_mul(h as usize).and_then(|p| p.checked_mul(4)) == Some(bytes)
}

/// Lazily initialized GPU pipeline and cached buffers/textures for textured mesh bodies.
pub struct TexturedMeshesGpu {
    opaque_pipeline: wgpu::RenderPipeline,
    blend_pipeline: wgpu::RenderPipeline,
    globals_buf: wgpu::Buffer,
    globals_bind: wgpu::BindGroup,
    mat_bgl: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    entries: HashMap<u64, MeshEntry>,
}

impl TexturedMeshesGpu {
    pub fn new(device: &wgpu::Device, target: crate::view::GpuTarget) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("tanit_textured_mesh_wgsl"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let globals_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tex_mesh_globals_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let mat_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tex_mesh_mat_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("tex_mesh_layout"),
            bind_group_layouts: &[Some(&globals_bgl), Some(&mat_bgl)],
            immediate_size: 0,
        });
        let globals_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("tex_mesh_globals"),
            size: GLOBALS_BYTES as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let globals_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tex_mesh_globals_bind"),
            layout: &globals_bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: globals_buf.as_entire_binding() }],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("tex_mesh_sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        const ATTRS: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2];
        let depth_for = |write: bool| {
            target.depth.map(|format| {
                let rev = target.reversed_depth();
                wgpu::DepthStencilState {
                    format,
                    depth_write_enabled: Some(write),
                    depth_compare: Some(if rev { wgpu::CompareFunction::GreaterEqual } else { wgpu::CompareFunction::LessEqual }),
                    stencil: wgpu::StencilState::default(),
                    // Bias slightly toward the camera so the textured overlay always beats the
                    // identical underlying untextured triangle despite f32 matrix rounding.
                    bias: wgpu::DepthBiasState { constant: if rev { 2 } else { -2 }, slope_scale: if rev { 1.0 } else { -1.0 }, clamp: 0.0 },
                }
            })
        };
        let make = |label: &str, blend: Option<wgpu::BlendState>, depth_write: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_tex_mesh"),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: VERT_STRIDE,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &ATTRS,
                    })],
                    compilation_options: Default::default(),
                },
                primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, cull_mode: None, ..Default::default() },
                depth_stencil: depth_for(depth_write),
                multisample: wgpu::MultisampleState { count: target.samples.max(1), mask: !0, alpha_to_coverage_enabled: false },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_tex_mesh"),
                    targets: &[Some(wgpu::ColorTargetState { format: target.format, blend, write_mask: wgpu::ColorWrites::ALL })],
                    compilation_options: Default::default(),
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            opaque_pipeline: make("tex_mesh_opaque", None, true),
            blend_pipeline: make("tex_mesh_blend", Some(wgpu::BlendState::ALPHA_BLENDING), false),
            globals_buf,
            globals_bind,
            mat_bgl,
            sampler,
            entries: HashMap::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Synchronize the GPU cache with `meshes`, returning true if any entry changed.
    pub fn sync(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, meshes: &[GpuTexturedMesh]) -> bool {
        let mut changed = false;
        let before = self.entries.len();
        self.entries.retain(|id, _| meshes.iter().any(|m| m.id == *id));
        if self.entries.len() != before {
            changed = true;
        }
        let max_dim = device.limits().max_texture_dimension_2d;
        for m in meshes {
            if let Some(existing) = self.entries.get_mut(&m.id)
                && existing.version == m.version
            {
                if existing.model != m.model
                    || existing.base_color != m.base_color
                    || existing.metallic != m.metallic
                    || existing.roughness != m.roughness
                    || existing.alpha_blend != m.alpha_blend
                {
                    let bytes = mat_uniform_bytes(m.model, m.base_color, m.metallic, m.roughness, m.alpha_blend);
                    queue.write_buffer(&existing.mat_buf, 0, &bytes);
                    existing.model = m.model;
                    existing.base_color = m.base_color;
                    existing.metallic = m.metallic;
                    existing.roughness = m.roughness;
                    existing.alpha_blend = m.alpha_blend;
                    changed = true;
                }
                continue;
            }
            if !texture_bytes_fit(m.width, m.height, m.rgba.len(), max_dim) {
                continue;
            }
            let Some((vbytes, index_count)) = build_vertices(m) else { continue };
            let mut ibytes = Vec::new();
            if ibytes.try_reserve_exact(m.indices.len().saturating_mul(4)).is_err() {
                continue;
            }
            for idx in m.indices.iter() {
                ibytes.extend_from_slice(&idx.to_le_bytes());
            }
            let vbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("tex_mesh_vb"),
                contents: &vbytes,
                usage: wgpu::BufferUsages::VERTEX,
            });
            let ibuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("tex_mesh_ib"),
                contents: &ibytes,
                usage: wgpu::BufferUsages::INDEX,
            });
            let mat_bytes = mat_uniform_bytes(m.model, m.base_color, m.metallic, m.roughness, m.alpha_blend);
            let mat_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("tex_mesh_mat"),
                contents: &mat_bytes,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
            let tex = device.create_texture_with_data(
                queue,
                &wgpu::TextureDescriptor {
                    label: Some("tex_mesh_base"),
                    size: wgpu::Extent3d { width: m.width, height: m.height, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &m.rgba,
            );
            let view = tex.create_view(&Default::default());
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("tex_mesh_bind"),
                layout: &self.mat_bgl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: mat_buf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                ],
            });
            self.entries.insert(
                m.id,
                MeshEntry {
                    version: m.version,
                    alpha_blend: m.alpha_blend,
                    model: m.model,
                    base_color: m.base_color,
                    metallic: m.metallic,
                    roughness: m.roughness,
                    mat_buf,
                    vbuf,
                    ibuf,
                    index_count,
                    bind,
                },
            );
            changed = true;
        }
        changed
    }

    pub fn update_globals(&self, queue: &wgpu::Queue, vp: [[f32; 4]; 4], back: [f32; 3], srgb_output: bool) {
        let mut bytes = [0u8; GLOBALS_BYTES];
        let mut off = 0usize;
        for col in vp {
            for v in col {
                bytes[off..off + 4].copy_from_slice(&v.to_le_bytes());
                off += 4;
            }
        }
        let b = [back[0], back[1], back[2], if srgb_output { 1.0 } else { 0.0 }];
        for v in b {
            bytes[off..off + 4].copy_from_slice(&v.to_le_bytes());
            off += 4;
        }
        queue.write_buffer(&self.globals_buf, 0, &bytes);
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'static>) {
        if self.entries.is_empty() {
            return;
        }
        pass.set_bind_group(0, &self.globals_bind, &[]);
        let mut has_opaque = false;
        let mut has_blend = false;
        for e in self.entries.values() {
            if e.alpha_blend {
                has_blend = true;
            } else {
                has_opaque = true;
            }
        }
        if has_opaque {
            pass.set_pipeline(&self.opaque_pipeline);
            for e in self.entries.values().filter(|e| !e.alpha_blend) {
                pass.set_bind_group(1, &e.bind, &[]);
                pass.set_vertex_buffer(0, e.vbuf.slice(..));
                pass.set_index_buffer(e.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..e.index_count, 0, 0..1);
            }
        }
        if has_blend {
            pass.set_pipeline(&self.blend_pipeline);
            for e in self.entries.values().filter(|e| e.alpha_blend) {
                pass.set_bind_group(1, &e.bind, &[]);
                pass.set_vertex_buffer(0, e.vbuf.slice(..));
                pass.set_index_buffer(e.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..e.index_count, 0, 0..1);
            }
        }
    }
}
