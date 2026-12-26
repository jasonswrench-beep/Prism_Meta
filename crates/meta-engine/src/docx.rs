//! Word documents, written directly as Office Open XML. From PrismStatistics (crates/prism-engine/src/export.rs): APA tables
//! with a bold number, an italic title, horizontal rules only and a note, and figures with alternative text.

use std::io::{Cursor, Write};

use crate::plots::Plot;
use crate::render;
use crate::tables::Table;
use crate::text::{runs, xml};
use crate::Result;

/// One piece of a document, in order.
pub enum Part {
    Heading(String),
    /// Text, which can hold `*italics*`.
    Text(String),
    Table(Table),
    /// A figure and its title.
    Figure(Plot, String),
    /// Small print, such as how an analysis was set up.
    Small(String),
}

fn w_runs(text: &str, props: &str, marked: bool) -> String {
    let pieces = if marked { runs(text) } else { vec![(text, false)] };
    pieces
        .iter()
        .map(|(t, i)| {
            let p = format!("{props}{}", if *i { "<w:i/>" } else { "" });
            let p = if p.is_empty() { p } else { format!("<w:rPr>{p}</w:rPr>") };
            format!("<w:r>{p}<w:t xml:space=\"preserve\">{}</w:t></w:r>", xml(t))
        })
        .collect()
}

fn para(style: &str, body: &str) -> String {
    format!("<w:p><w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr>{body}</w:p>")
}

/// Column widths that fit the longest text in each, in twentieths of a point, within the page's 6.5 inches. When that is
/// too wide, the columns whose text can go over two lines give way first, so that no word or number is broken.
fn widths(t: &Table) -> Vec<usize> {
    const PAGE: usize = 9360;
    // Capitals are wider than the other letters.
    let letter = |c: char| if c == '*' { 0 } else if c.is_uppercase() { 165 } else { 125 };
    let width = |s: &str| (s.chars().map(letter).sum::<usize>() + 160).clamp(900, 4000);
    let word = |s: &str| s.split_whitespace().map(width).max().unwrap_or(900);
    let widest = |i: usize, of: &dyn Fn(&str) -> usize| t.rows.iter().chain([&t.columns]).filter_map(|r| r.get(i)).map(|c| of(c)).max().unwrap_or(900);
    // An interval or a p value stays on one line.
    let least = |s: &str| if s.contains(char::is_alphabetic) { word(s) } else { width(s) };
    let full: Vec<usize> = (0..t.columns.len()).map(|i| widest(i, &width)).collect();
    let narrow: Vec<usize> = (0..t.columns.len()).map(|i| widest(i, &least)).collect();
    let (total, floor): (usize, usize) = (full.iter().sum(), narrow.iter().sum());
    if total <= PAGE {
        full
    } else if floor >= PAGE {
        narrow.iter().map(|w| w * PAGE / floor).collect()
    } else {
        full.iter().zip(&narrow).map(|(f, n)| n + (f - n) * (PAGE - floor) / (total - floor)).collect()
    }
}

fn table(t: &Table, number: usize) -> String {
    let mut s = para("TableNumber", &w_runs(&format!("Table {number}"), "", false)) + &para("TableTitle", &w_runs(&t.title, "", false));
    let line = |side: &str, size: u32| format!("<w:{side} w:val=\"single\" w:sz=\"{size}\" w:space=\"0\" w:color=\"000000\"/>");
    let widths = widths(t);
    s += &format!(
        "<w:tbl><w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/><w:tblBorders>{}{}</w:tblBorders><w:tblLayout w:type=\"autofit\"/><w:tblCellMar><w:left w:w=\"80\" w:type=\"dxa\"/><w:right w:w=\"80\" w:type=\"dxa\"/></w:tblCellMar><w:tblLook w:val=\"0020\" w:firstRow=\"1\" w:lastRow=\"0\" w:firstColumn=\"0\" w:lastColumn=\"0\" w:noHBand=\"1\" w:noVBand=\"1\"/></w:tblPr><w:tblGrid>{}</w:tblGrid>",
        line("top", 12),
        line("bottom", 12),
        widths.iter().map(|w| format!("<w:gridCol w:w=\"{w}\"/>")).collect::<String>()
    );
    // The summary table's row names have italics marks. Study names are the person's own text.
    let named = t.columns[0] == "Statistic";
    let cell = |text: &str, i: usize, head: bool| {
        let border = if head { format!("<w:tcBorders>{}</w:tcBorders>", line("bottom", 6)) } else { String::new() };
        let center = if i > 0 { "<w:jc w:val=\"center\"/>" } else { "" };
        format!("<w:tc><w:tcPr><w:tcW w:w=\"{}\" w:type=\"dxa\"/>{border}</w:tcPr><w:p><w:pPr><w:pStyle w:val=\"TableText\"/>{center}</w:pPr>{}</w:p></w:tc>", widths[i], w_runs(text, "", head || (named && i == 0)))
    };
    s += "<w:tr><w:trPr><w:cantSplit/><w:tblHeader/></w:trPr>";
    s += &t.columns.iter().enumerate().map(|(i, c)| cell(c, i, true)).collect::<String>();
    s += "</w:tr>";
    for r in &t.rows {
        s += "<w:tr><w:trPr><w:cantSplit/></w:trPr>";
        s += &r.iter().enumerate().map(|(i, c)| cell(c, i, false)).collect::<String>();
        s += "</w:tr>";
    }
    s + "</w:tbl>" + &para("TableNote", &w_runs(&format!("*Note.* {}", t.note), "", true))
}

/// A picture as large as fits a page: 6.5 inches wide or 8 inches high.
fn picture(id: usize, plot: &Plot) -> String {
    const INCH: f64 = 914_400.0;
    let (w, h) = render::size(&plot.svg);
    // 96 pixels to the inch, and never enlarged.
    let scale = (6.5 / (w / 96.0)).min(8.0 / (h / 96.0)).min(1.0);
    let (cx, cy) = ((w / 96.0 * scale * INCH) as i64, (h / 96.0 * scale * INCH) as i64);
    let alt = xml(&plot.alt);
    format!("<w:p><w:pPr><w:spacing w:after=\"240\"/></w:pPr><w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:docPr id=\"{id}\" name=\"Figure {id}\" descr=\"{alt}\"/><wp:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect=\"1\"/></wp:cNvGraphicFramePr><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic><pic:nvPicPr><pic:cNvPr id=\"{id}\" name=\"figure{id}.png\" descr=\"{alt}\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"rIdImg{id}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>")
}

const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
const NS: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"";

fn styles() -> String {
    let style = |id: &str, name: &str, own: bool, ppr: &str, rpr: &str| {
        let custom = if own { " w:customStyle=\"1\"" } else { "" };
        format!("<w:style w:type=\"paragraph\"{custom} w:styleId=\"{id}\"><w:name w:val=\"{name}\"/><w:basedOn w:val=\"Normal\"/><w:qFormat/><w:pPr>{ppr}</w:pPr><w:rPr>{rpr}</w:rPr></w:style>")
    };
    let size = |n: u32| format!("<w:sz w:val=\"{n}\"/><w:szCs w:val=\"{n}\"/>");
    let all = [
        style("Title", "Title", false, "<w:spacing w:after=\"240\"/>", &format!("<w:b/>{}", size(32))),
        style("Heading1", "heading 1", false, "<w:keepNext/><w:spacing w:before=\"360\" w:after=\"60\"/><w:outlineLvl w:val=\"0\"/>", &format!("<w:b/>{}", size(28))),
        style("Results", "Results Paragraph", true, "<w:spacing w:line=\"480\" w:lineRule=\"auto\"/><w:ind w:firstLine=\"720\"/>", ""),
        style("TableNumber", "Table Number", true, "<w:keepNext/><w:spacing w:before=\"240\" w:after=\"0\"/>", "<w:b/>"),
        style("TableTitle", "Table Title", true, "<w:keepNext/><w:spacing w:after=\"120\"/>", "<w:i/>"),
        style("TableText", "Table Text", true, "<w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/>", ""),
        style("TableNote", "Table Note", true, "<w:spacing w:before=\"60\" w:after=\"240\"/>", &size(22)),
        style("Small", "Small Print", true, "", &format!("<w:color w:val=\"555555\"/>{}", size(20))),
    ];
    format!(
        "{HEAD}<w:styles {NS}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\" w:cs=\"Times New Roman\" w:eastAsia=\"Times New Roman\"/>{}<w:lang w:val=\"en-US\"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after=\"120\" w:line=\"276\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/></w:style><w:style w:type=\"table\" w:default=\"1\" w:styleId=\"TableNormal\"><w:name w:val=\"Normal Table\"/><w:tblPr><w:tblInd w:w=\"0\" w:type=\"dxa\"/><w:tblCellMar><w:top w:w=\"0\" w:type=\"dxa\"/><w:left w:w=\"108\" w:type=\"dxa\"/><w:bottom w:w=\"0\" w:type=\"dxa\"/><w:right w:w=\"108\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr></w:style>{}</w:styles>",
        size(24),
        all.concat()
    )
}

pub fn document(title: &str, parts: &[Part]) -> Result<Vec<u8>> {
    let mut body = if title.is_empty() { String::new() } else { para("Title", &w_runs(title, "", false)) };
    let (mut tables, mut images) = (0, Vec::new());
    for p in parts {
        body += &match p {
            Part::Heading(t) => para("Heading1", &w_runs(t, "", false)),
            Part::Text(t) => t.split('\n').filter(|l| !l.trim().is_empty()).map(|l| para("Results", &w_runs(l, "", true))).collect(),
            Part::Small(t) => para("Small", &w_runs(t, "", true)),
            Part::Table(t) => {
                tables += 1;
                table(t, tables)
            }
            Part::Figure(plot, title) => {
                images.push(render::png(&plot.svg)?);
                let id = images.len();
                para("TableNumber", &w_runs(&format!("Figure {id}"), "", false)) + &para("TableTitle", &w_runs(title, "", false)) + &picture(id, plot)
            }
        };
    }
    let document = format!("{HEAD}<w:document {NS}><w:body>{body}<w:sectPr><w:pgSz w:w=\"12240\" w:h=\"15840\"/><w:pgMar w:top=\"1440\" w:right=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>");
    let rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let links: String = (1..=images.len()).map(|i| format!("<Relationship Id=\"rIdImg{i}\" Type=\"{rel}/image\" Target=\"media/figure{i}.png\"/>")).collect();
    let word = "application/vnd.openxmlformats-officedocument.wordprocessingml";
    let files = [
        ("[Content_Types].xml", format!("{HEAD}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"png\" ContentType=\"image/png\"/><Override PartName=\"/word/document.xml\" ContentType=\"{word}.document.main+xml\"/><Override PartName=\"/word/styles.xml\" ContentType=\"{word}.styles+xml\"/><Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/></Types>")),
        ("_rels/.rels", format!("{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{rel}/officeDocument\" Target=\"word/document.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/></Relationships>")),
        ("word/_rels/document.xml.rels", format!("{HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{rel}/styles\" Target=\"styles.xml\"/>{links}</Relationships>")),
        ("docProps/core.xml", format!("{HEAD}<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title><dc:creator>Prism Meta</dc:creator></cp:coreProperties>", xml(title))),
        ("word/styles.xml", styles()),
        ("word/document.xml", document),
    ];
    let failed = |e: String| format!("The document couldn't be made: {e}");
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let named = files.iter().map(|(n, b)| (n.to_string(), b.as_bytes())).chain(images.iter().enumerate().map(|(i, b)| (format!("word/media/figure{}.png", i + 1), b.as_slice())));
    for (name, bytes) in named {
        zip.start_file(name, options).map_err(|e| failed(e.to_string()))?;
        zip.write_all(bytes).map_err(|e| failed(e.to_string()))?;
    }
    Ok(zip.finish().map_err(|e| failed(e.to_string()))?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_tables_break_between_words_only() {
        let row = |c: [&str; 7]| c.map(String::from).to_vec();
        let columns = row(["Study", "Residual", "DFFITS", "Cook's *D*", "Covariance ratio", "Hat value", "Flag"]);
        let t = Table { title: String::new(), columns, rows: vec![row(["Hazlett-Stevens & Oren", "−0.14", "−0.09", "0.01", "1.15", "0.06", "Outlier, influential"])], note: String::new() };
        let w = widths(&t);
        assert!(w.iter().sum::<usize>() <= 9360, "{w:?}");
        for (w, word) in w.iter().zip(["Hazlett-Stevens", "Residual", "DFFITS", "Cook's", "Covariance", "value", "influential"]) {
            assert!(*w >= word.len() * 125 + 160, "{word}: {w}");
        }
    }
}
