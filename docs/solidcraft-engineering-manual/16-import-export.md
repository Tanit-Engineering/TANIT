# 16. Import & Export Formats

## 1. Overview of Supported File Formats

SolidCraft provides extensive import and export capabilities for standard 3D CAD, 2D vector, mesh, and technical drawing formats (`crates/io`, `crates/exchange`, `crates/cadmpeg`):

| File Format | Extension | Capabilities | Internal Codec Crate |
|---|---|---|---|
| **SolidCraft Design** | `.sc` | Native Read / Write (Full parametric history) | `solidcraft-format`, `solidcraft-doc` |
| **STEP (ISO 10303-21)** | `.step`, `.stp` | Exact B-Rep Import / Export (Part 21) | `solidcore-step`, `cadmpeg-codec-step` |
| **IGES** | `.iges`, `.igs` | Exact Surface / Wireframe Import / Export | `cadmpeg-codec-iges` |
| **3MF** | `.3mf` | 3D Manufacturing Format Mesh Import / Export | `crates/io/src/zip_3mf.rs` |
| **STL** | `.stl` | ASCII & Binary Triangle Mesh Import / Export | `crates/io/src/stl.rs` |
| **OBJ** | `.obj` | Wavefront Polygon Mesh Import / Export | `crates/io/src/obj.rs` |
| **glTF / GLB** | `.gltf`, `.glb` | glTF 2.0 Mesh Import / Export | `gltf` crate, `crates/io` |
| **DXF** | `.dxf` | 2D Vector CAD Sketch / Sheet Import / Export | `crates/io/src/dxf.rs`, `solidcraft-sketch` |
| **PDF** | `.pdf` | 2D Technical Drawing Sheet PDF Export | `pdf-writer`, `flate2` |
| **OpenUSD** | `.usd`, `.usdz` | Universal Scene Description Mesh Import | `cadmpeg-codec-usd` |
| **Rhino & FreeCAD** | `.3dm`, `.FCStd` | Native File Inspection & Geometry Import | `cadmpeg-codec-rhino`, `cadmpeg-codec-freecad` |

---

## 2. STEP (ISO 10303-21) Pipeline Architecture

STEP import and export is handled by `solidcore-step` and `cadmpeg-codec-step`:

```text
[STEP Part 21 File (.step)]
           |
           v
[Encoding Normalization] -> Decodes GBK/Shift_JIS/UTF-8 text via `encoding_rs` & `chardetng`
           |
           v
[Part 21 Parser] ---------> Parses `#123=ADVANCED_FACE(...)` entity topology graph
           |
           v
[B-Rep Reconstruction] --> Assembles vertices, edges, wires, faces, & surfaces (`solidcore-step`)
           |
           v
[Record Validation] ------> Validates geometric closed manifold consistency (`solidcore-record`)
           |
           v
[Import Feature] ---------> Inserts `Brep` solid body as an `Import` feature in `Document`
```

---

## 3. 2D Vector & Technical Drawing Export (DXF & PDF)

- **DXF Vector Export (`crates/io/src/dxf.rs`):** Converts 2D sketch curves or technical drawing view projections into standard AutoCAD DXF entities (`LINE`, `ARC`, `CIRCLE`, `LWPOLYLINE`, `HATCH`).
- **PDF Drawing Export (`crates/feature-drawing`):** Generates multi-sheet PDF documents via `pdf-writer`. Drawing lines, hatching patterns, dimensions, and title block text are converted directly into vector PDF streams with Deflate compression (`flate2`).
