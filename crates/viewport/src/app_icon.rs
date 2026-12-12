//! The shared TANIT application mark, rasterised for native windows and package exports.

const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128" fill="rgb(46, 160, 67)" width="128" height="128">
    <g>
        <circle cx="64" cy="24" r="11"/>
        <polygon points="18,34 26,34 34,44 94,44 102,34 110,34 98,51 30,51"/>
        <polygon points="64,57 24,112 104,112"/>
    </g>
</svg>"#;

/// Render the authored TANIT mark as row-major, straight-alpha RGBA pixels.
///
/// Returns an error unless `size` is in `1..=2048`; the image is `size` pixels square.
pub fn rgba(size: usize) -> Result<Vec<u8>, String> {
    if !(1..=2048).contains(&size) {
        return Err("icon size must be 1..=2048".into());
    }
    let side = u32::try_from(size).map_err(|_| "icon size is too large")?;
    let no_files: resvg::usvg::ImageHrefStringResolverFn = Box::new(|_, _| None);
    let mut options = resvg::usvg::Options::default();
    options.image_href_resolver.resolve_string = no_files;
    let tree = resvg::usvg::Tree::from_data(SVG.as_bytes(), &options).map_err(|e| format!("TANIT app mark cannot be read: {e}"))?;
    let dimensions = tree.size();
    let (width, height) = (dimensions.width(), dimensions.height());
    if !(width > 0.0 && height > 0.0 && width.is_finite() && height.is_finite()) {
        return Err("TANIT app mark has no finite size".into());
    }
    let scale = side as f32 / width.max(height);
    let x = (side as f32 - width * scale) * 0.5;
    let y = (side as f32 - height * scale) * 0.5;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(side, side).ok_or_else(|| "TANIT app mark picture cannot be made".to_string())?;
    let transform = resvg::tiny_skia::Transform::from_scale(scale, scale).post_translate(x, y);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    let mut rgba = Vec::new();
    rgba.try_reserve_exact(size.saturating_mul(size).saturating_mul(4)).map_err(|_| "not enough memory for the app mark")?;
    for pixel in pixmap.pixels() {
        let color = pixel.demultiply();
        rgba.extend_from_slice(&[color.red(), color.green(), color.blue(), color.alpha()]);
    }
    Ok(rgba)
}

#[cfg(test)]
mod tests {
    #[test]
    fn shared_mark_has_transparency_and_tanit_green_at_window_and_package_sizes() {
        for size in [16, 24, 32, 48, 64, 128, 256] {
            let pixels = super::rgba(size).expect("valid TANIT mark");
            assert_eq!(pixels.len(), size * size * 4);
            assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[3] == 0));
            assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[3] == 255 && p[1] > p[0]));
        }
        assert!(super::rgba(0).is_err());
        assert!(super::rgba(2049).is_err());
    }

    #[test]
    fn shared_mark_keeps_its_viewbox_proportions_and_authored_shape() {
        let size = 128;
        let pixels = super::rgba(size).expect("valid TANIT mark");
        let rows = pixels.as_chunks::<4>().0;
        let alpha = |x: usize, y: usize| rows[y * size + x][3];
        assert_eq!(alpha(0, 0), 0);
        assert!(alpha(64, 24) > 0, "the round head is present");
        assert!(alpha(64, 80) > 0, "the triangular body is present");
        assert_eq!(rows.iter().filter(|pixel| pixel[3] == 255 && pixel[1] > pixel[0]).count() > 0, true);
    }
}
