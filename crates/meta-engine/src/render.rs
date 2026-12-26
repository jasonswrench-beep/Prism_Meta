//! Plots as PNG and PDF. Text is drawn in the computer's own fonts (Arial on Windows), and the PDF carries the letters it
//! uses, so it looks the same elsewhere.

use std::sync::{Arc, LazyLock};

use svg2pdf::usvg::{fontdb::Database, ImageHrefResolver, Options, Tree};

use crate::Result;

static FONTS: LazyLock<Arc<Database>> = LazyLock::new(|| {
    let mut db = Database::new();
    db.load_system_fonts();
    Arc::new(db)
});

/// The most pixels a PNG may have, so that a plot of thousands of studies can't use up the memory.
const MAX_PIXELS: f32 = 60e6;

fn tree(svg: &str) -> Result<Tree> {
    if FONTS.is_empty() {
        return Err("No fonts were found on this computer, so the plot can't be drawn. Save it as SVG instead.".into());
    }
    // Pictures come only from this program and hold no images, so nothing outside the text is ever read.
    let images = ImageHrefResolver { resolve_data: Box::new(|_, _, _| None), resolve_string: Box::new(|_, _| None) };
    let options = Options { fontdb: FONTS.clone(), image_href_resolver: images, resources_dir: None, ..Default::default() };
    Tree::from_str(svg, &options).map_err(|e| format!("The plot couldn't be drawn: {e}"))
}

/// Three times the size on screen: about 300 dots per inch at the width of a page.
pub fn png(svg: &str) -> Result<Vec<u8>> {
    let tree = tree(svg)?;
    let (w, h) = (tree.size().width(), tree.size().height());
    let scale = (MAX_PIXELS / (w * h)).sqrt().min(3.0);
    let mut map = resvg::tiny_skia::Pixmap::new((w * scale) as u32, (h * scale) as u32).ok_or("The plot is too large to draw.")?;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut map.as_mut());
    map.encode_png().map_err(|e| format!("The plot couldn't be drawn: {e}"))
}

pub fn pdf(svg: &str) -> Result<Vec<u8>> {
    // 96 pixels to the inch, as on screen.
    let page = svg2pdf::PageOptions { dpi: 96.0 };
    svg2pdf::to_pdf(&tree(svg)?, svg2pdf::ConversionOptions::default(), page).map_err(|e| format!("The PDF couldn't be made: {e}"))
}

/// A plot's width and height, from the SVG's own first tag.
pub fn size(svg: &str) -> (f64, f64) {
    let of = |name: &str| svg.split_once(&format!(" {name}=\"")).and_then(|(_, r)| r.split('"').next()?.parse().ok()).unwrap_or(1.0);
    (of("width"), of("height"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_plot_becomes_a_picture_and_a_page() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 90 30" width="90" height="30" font-family="Arial, sans-serif"><rect width="90" height="30" fill="#fff"/><text x="5" y="20">Study</text></svg>"##;
        assert!(super::png(svg).unwrap().starts_with(b"\x89PNG"));
        assert!(super::pdf(svg).unwrap().starts_with(b"%PDF"));
        assert_eq!(super::size(svg), (90.0, 30.0));
        assert!(super::png("not a picture").is_err());
    }
}
