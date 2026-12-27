//! Excelシート上の図形・テキストボックスを描くための補助。
//!
//! 表の描画エンジンは画像とグラフしか描かない。一方、図形の中身(DrawingML)は
//! PowerPointと共通なので、図形1個を「1枚のスライド」に包んでpptxエンジンに
//! 描かせ、透明背景の画像としてシートに重ねる。

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read, Write};

use betteroffice_pptx as pptx;
use roxmltree::{Document, Node};

const R_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const P_NS: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const A_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const XDR_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing";
const EMU: f64 = 9525.0;
/// 影・太線・矢印が枠からはみ出す分の余白(px)。
const MARGIN: f64 = 24.0;
const MAX_SHAPES: usize = 2000;

pub type Archive<'a> = zip::ZipArchive<Cursor<&'a [u8]>>;

/// セル(列, 行)とその中のずれ(px)。
#[derive(Clone, Copy, Debug)]
pub struct Corner {
    pub col: u32,
    pub row: u32,
    pub dx: f64,
    pub dy: f64,
}

#[derive(Clone, Copy, Debug)]
enum Anchor {
    Two(Corner, Corner),
    One(Corner, f64, f64),
    Absolute(f64, f64, f64, f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Anchor {
    fn rect(&self, at: &dyn Fn(Corner) -> (f64, f64)) -> Rect {
        match *self {
            Anchor::Two(from, to) => {
                let ((x, y), (x2, y2)) = (at(from), at(to));
                Rect { x, y, w: (x2 - x).max(0.0), h: (y2 - y).max(0.0) }
            }
            Anchor::One(from, w, h) => {
                let (x, y) = at(from);
                Rect { x, y, w, h }
            }
            Anchor::Absolute(x, y, w, h) => Rect { x, y, w, h },
        }
    }
}

struct Shape {
    rect: Rect,
    slide: usize,
}

/// 1シート分の図形。
#[derive(Default)]
pub struct SheetShapes {
    shapes: Vec<Shape>,
    deck: Option<pptx::Presentation>,
    /// 画像・グラフも含めた、描画物の右下端(シートpx)。スクロール範囲に使う。
    pub extent: (f64, f64),
    cache: RefCell<HashMap<(usize, u32), Option<Sprite>>>,
}

struct Sprite {
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

/// ブック全体の部品の場所。
pub struct Parts {
    /// シートの並び順に (名前, 非表示か, 図面パーツ)
    pub sheets: Vec<(bool, Option<String>)>,
}

fn read_text(archive: &mut Archive, path: &str) -> Option<String> {
    let mut bytes = Vec::new();
    archive.by_name(path).ok()?.take(64 << 20).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8(bytes).ok()?;
    Some(text.strip_prefix('\u{feff}').map(str::to_owned).unwrap_or(text))
}

/// `base` から見た相対パスをパッケージ内の絶対パスにする。
fn resolve(base: &str, target: &str) -> String {
    if let Some(absolute) = target.strip_prefix('/') {
        return absolute.to_owned();
    }
    let mut parts: Vec<&str> = base.split('/').collect();
    parts.pop();
    for part in target.split('/') {
        match part {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            part => parts.push(part),
        }
    }
    parts.join("/")
}

struct Rel {
    id: String,
    kind: String,
    target: String,
    external: bool,
}

fn rels(archive: &mut Archive, part: &str) -> Vec<Rel> {
    let (dir, file) = part.rsplit_once('/').unwrap_or(("", part));
    let Some(xml) = read_text(archive, &format!("{dir}/_rels/{file}.rels")) else {
        return Vec::new();
    };
    let Ok(doc) = Document::parse(&xml) else {
        return Vec::new();
    };
    doc.root_element()
        .children()
        .filter_map(|n| {
            let external = n.attribute("TargetMode") == Some("External");
            let target = n.attribute("Target")?;
            Some(Rel {
                id: n.attribute("Id")?.to_owned(),
                kind: n.attribute("Type")?.rsplit('/').next()?.to_owned(),
                target: if external { target.to_owned() } else { resolve(part, target) },
                external,
            })
        })
        .collect()
}

impl Parts {
    pub fn read(archive: &mut Archive) -> Self {
        let workbook = "xl/workbook.xml";
        let links = rels(archive, workbook);
        let mut sheets = Vec::new();
        let xml = read_text(archive, workbook).unwrap_or_default();
        if let Ok(doc) = Document::parse(&xml) {
            for node in doc.descendants().filter(|n| n.tag_name().name() == "sheet") {
                let hidden = matches!(node.attribute("state"), Some("hidden" | "veryHidden"));
                let drawing = node
                    .attributes()
                    .find(|a| a.name() == "id")
                    .and_then(|a| links.iter().find(|l| l.id == a.value()))
                    .and_then(|sheet| {
                        rels(archive, &sheet.target).into_iter().find(|l| l.kind == "drawing")
                    })
                    .map(|l| l.target);
                sheets.push((hidden, drawing));
            }
        }
        Self { sheets }
    }
}

fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    node.children().find(|n| n.tag_name().name() == name)
}

fn number(node: Node, name: &str) -> f64 {
    child(node, name).and_then(|n| n.text()).and_then(|t| t.trim().parse().ok()).unwrap_or(0.0)
}

fn attr(node: Node, name: &str) -> f64 {
    node.attribute(name).and_then(|v| v.parse().ok()).unwrap_or(0.0)
}

fn corner(node: Node) -> Corner {
    Corner {
        col: number(node, "col") as u32,
        row: number(node, "row") as u32,
        dx: number(node, "colOff") / EMU,
        dy: number(node, "rowOff") / EMU,
    }
}

fn anchor(node: Node) -> Option<Anchor> {
    let size = |n: Node| (attr(n, "cx") / EMU, attr(n, "cy") / EMU);
    match node.tag_name().name() {
        "twoCellAnchor" => {
            Some(Anchor::Two(corner(child(node, "from")?), corner(child(node, "to")?)))
        }
        "oneCellAnchor" => {
            let (w, h) = size(child(node, "ext")?);
            Some(Anchor::One(corner(child(node, "from")?), w, h))
        }
        "absoluteAnchor" => {
            let (pos, (w, h)) = (child(node, "pos")?, size(child(node, "ext")?));
            Some(Anchor::Absolute(attr(pos, "x") / EMU, attr(pos, "y") / EMU, w, h))
        }
        _ => None,
    }
}

impl SheetShapes {
    /// `at` はセルの角をシートpxに直す関数。
    pub fn load(archive: &mut Archive, part: &str, at: &dyn Fn(Corner) -> (f64, f64)) -> Self {
        let mut out = Self::default();
        let Some(xml) = read_text(archive, part) else {
            return out;
        };
        let Ok(doc) = Document::parse(&xml) else {
            return out;
        };
        let root = doc.root_element();
        let mut slides = Vec::new();
        for node in root.children() {
            let Some(anchor) = anchor(node) else {
                continue;
            };
            let rect = anchor.rect(at);
            out.extent.0 = out.extent.0.max(rect.x + rect.w);
            out.extent.1 = out.extent.1.max(rect.y + rect.h);
            let Some(shape) = node
                .children()
                .find(|n| matches!(n.tag_name().name(), "sp" | "cxnSp" | "grpSp"))
            else {
                continue;
            };
            let hidden = shape
                .descendants()
                .find(|n| n.tag_name().name() == "cNvPr")
                .is_some_and(|n| matches!(n.attribute("hidden"), Some("1" | "true")));
            if hidden || out.shapes.len() >= MAX_SHAPES {
                continue;
            }
            if let Some((xml, rect)) = slide_xml(&xml, root, shape, rect) {
                out.shapes.push(Shape { rect, slide: slides.len() });
                // 白地と黒地の2枚を作り、差から透明度を求める(`sprite`)。
                slides.push(xml.replacen("@PAPER@", "FFFFFF", 1));
                slides.push(xml.replacen("@PAPER@", "000000", 1));
            }
        }
        if !slides.is_empty() {
            let links = rels(archive, part);
            out.deck = build_deck(archive, &slides, &links)
                .and_then(|bytes| pptx::Presentation::open(&bytes).ok());
        }
        out
    }

    pub fn is_missing(&self) -> bool {
        !self.shapes.is_empty() && self.deck.is_none()
    }

    /// シートの `(x, y)` を左上とする `canvas` の、縦横 `area`(px: x0,y0,x1,y1)に重ねる。
    pub fn paint(
        &self,
        canvas: &mut [u8],
        stride: usize,
        area: (usize, usize, usize, usize),
        origin: (f64, f64),
        scale: f32,
    ) {
        let Some(deck) = &self.deck else {
            return;
        };
        let (x0, y0, x1, y1) = area;
        let s = f64::from(scale);
        let mut cache = self.cache.borrow_mut();
        // 倍率が変わったら古い倍率の画像は捨てる
        cache.retain(|(_, key), _| *key == scale.to_bits());
        for shape in &self.shapes {
            let left = (x0 as f64 + (shape.rect.x - origin.0) * s).round() as i64;
            let top = (y0 as f64 + (shape.rect.y - origin.1) * s).round() as i64;
            let right = left + (shape.rect.w * s).ceil() as i64;
            let bottom = top + (shape.rect.h * s).ceil() as i64;
            if right <= x0 as i64 || bottom <= y0 as i64 || left >= x1 as i64 || top >= y1 as i64 {
                continue;
            }
            let sprite = cache
                .entry((shape.slide, scale.to_bits()))
                .or_insert_with(|| sprite(deck, shape, scale));
            if let Some(sprite) = sprite {
                blend(canvas, stride, area, sprite, left, top);
            }
        }
    }
}

/// エンジンは必ず不透明な紙の上に描くので、白地と黒地の描画結果を比べて
/// 透明度を逆算する。スライドの大きさは全図形で共通なので、図形の部分だけを
/// 切り出して持つ。
fn sprite(deck: &pptx::Presentation, shape: &Shape, scale: f32) -> Option<Sprite> {
    let model = deck.model();
    let side = model.width_emu.max(model.height_emu) as f64 / EMU;
    if side * f64::from(scale) > 8000.0 {
        return None;
    }
    let options = pptx::RenderOptions { scale, ..Default::default() };
    let draw = |slide| {
        let png = deck.render_png(pptx::PngTarget { slide }, &options).ok()?;
        crate::engine::decode(&png.bytes).ok()
    };
    let (white, black) = (draw(shape.slide)?, draw(shape.slide + 1)?);
    let size = |v: f64, max: usize| ((v * f64::from(scale)).ceil() as usize).min(max);
    let width = size(shape.rect.w, white.width);
    let height = size(shape.rect.h, white.height);
    let mut rgba = Vec::with_capacity(width * height * 4);
    for row in 0..height {
        let line = row * white.width * 4..(row * white.width + width) * 4;
        let pairs = white.rgba[line.clone()].chunks_exact(4).zip(black.rgba[line].chunks_exact(4));
        for (w, b) in pairs {
            let gap = (0..3).map(|c| u32::from(w[c].saturating_sub(b[c]))).sum::<u32>() / 3;
            let alpha = 255 - gap.min(255);
            for c in 0..3 {
                rgba.push((u32::from(b[c]) * 255).checked_div(alpha).unwrap_or(0).min(255) as u8);
            }
            rgba.push(alpha as u8);
        }
    }
    Some(Sprite { width, height, rgba })
}

fn blend(
    canvas: &mut [u8],
    stride: usize,
    (x0, y0, x1, y1): (usize, usize, usize, usize),
    sprite: &Sprite,
    left: i64,
    top: i64,
) {
    for sy in 0..sprite.height {
        let y = top + sy as i64;
        if y < y0 as i64 || y >= y1 as i64 {
            continue;
        }
        for sx in 0..sprite.width {
            let x = left + sx as i64;
            if x < x0 as i64 || x >= x1 as i64 {
                continue;
            }
            let from = &sprite.rgba[(sy * sprite.width + sx) * 4..][..4];
            let alpha = u32::from(from[3]);
            if alpha == 0 {
                continue;
            }
            let to = &mut canvas[(y as usize * stride + x as usize) * 4..][..4];
            for c in 0..3 {
                to[c] = ((u32::from(from[c]) * alpha + u32::from(to[c]) * (255 - alpha) + 127) / 255) as u8;
            }
        }
    }
}

/// エンジンがただの四角で描いてしまう図形を、見た目の近い対応済みの図形に読み替える。
const SHAPE_ALIASES: [(&str, &str); 3] = [
    ("prst=\"flowChartMagneticDisk\"", "prst=\"can\""),
    ("prst=\"flowChartAlternateProcess\"", "prst=\"roundRect\""),
    ("prst=\"flowChartPreparation\"", "prst=\"hexagon\""),
];

fn familiar_shapes(xml: &str) -> String {
    SHAPE_ALIASES.iter().fold(xml.to_owned(), |xml, (from, to)| xml.replace(from, to))
}

/// pptxの中に読み替えの必要な図形があれば、読み替えたコピーを返す(元ファイルは変えない)。
pub fn familiar_deck(archive: &mut Archive) -> Option<Vec<u8>> {
    let names: Vec<String> = archive.file_names().map(str::to_owned).collect();
    let mut changed = HashMap::new();
    for name in names.iter().filter(|n| n.starts_with("ppt/slide") && n.ends_with(".xml")) {
        let Some(xml) = read_text(archive, name) else {
            continue;
        };
        if SHAPE_ALIASES.iter().any(|(from, _)| xml.contains(from)) {
            changed.insert(name.clone(), familiar_shapes(&xml));
        }
    }
    if changed.is_empty() {
        return None;
    }
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Stored);
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let file = archive.by_index_raw(index).ok()?;
        if let Some(xml) = changed.get(file.name()) {
            out.start_file(file.name(), options).ok()?;
            out.write_all(xml.as_bytes()).ok()?;
        } else {
            out.raw_copy_file(file).ok()?;
        }
    }
    Some(out.finish().ok()?.into_inner())
}

/// 図形をスライド左上(余白の内側)へ移したスライドXMLと、余白込みのシート上の範囲。
fn slide_xml(source: &str, root: Node, shape: Node, rect: Rect) -> Option<(String, Rect)> {
    let properties = shape
        .children()
        .find(|n| matches!(n.tag_name().name(), "spPr" | "grpSpPr"))?;
    let xfrm = child(properties, "xfrm")?;
    let (off, ext) = (child(xfrm, "off")?, child(xfrm, "ext")?);
    // 回転した図形は、アンカーの枠ではなく回転前の大きさを中心に合わせて置く。
    let (w, h) = if attr(xfrm, "rot") != 0.0 {
        (attr(ext, "cx") / EMU, attr(ext, "cy") / EMU)
    } else {
        (rect.w, rect.h)
    };
    let reach = if attr(xfrm, "rot") != 0.0 { w.hypot(h) } else { 0.0 };
    let outer = Rect {
        x: rect.x + rect.w / 2.0 - w.max(reach) / 2.0 - MARGIN,
        y: rect.y + rect.h / 2.0 - h.max(reach) / 2.0 - MARGIN,
        w: w.max(reach) + MARGIN * 2.0,
        h: h.max(reach) + MARGIN * 2.0,
    };
    let emu = |v: f64| (v * EMU).round() as i64;
    let new_off = format!(
        r#"<a:off xmlns:a="{A_NS}" x="{}" y="{}"/>"#,
        emu((outer.w - w) / 2.0),
        emu((outer.h - h) / 2.0)
    );
    let new_ext = format!(r#"<a:ext xmlns:a="{A_NS}" cx="{}" cy="{}"/>"#, emu(w), emu(h));
    let range = shape.range();
    let mut body = String::with_capacity(range.len() + 256);
    body.push_str(&source[range.start..off.range().start]);
    body.push_str(&new_off);
    body.push_str(&source[off.range().end..ext.range().start]);
    body.push_str(&new_ext);
    body.push_str(&source[ext.range().end..range.end]);

    // 図形の要素名はExcelとPowerPointで同じなので、名前空間だけを読み替える。
    let mut declared = HashSet::new();
    let mut xmlns = String::new();
    for ns in shape.namespaces().chain(root.namespaces()) {
        let Some(name) = ns.name() else {
            continue;
        };
        if name != "xml" && declared.insert(name.to_owned()) {
            let uri = if ns.uri() == XDR_NS { P_NS } else { ns.uri() };
            xmlns.push_str(&format!(r#" xmlns:{name}="{uri}""#));
        }
    }
    let body = familiar_shapes(&body.replace(XDR_NS, P_NS));
    Some((
        format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><q:sld xmlns:q="{P_NS}"{xmlns}><q:cSld><q:bg><q:bgPr><a:solidFill xmlns:a="{A_NS}"><a:srgbClr val="@PAPER@"/></a:solidFill><a:effectLst xmlns:a="{A_NS}"/></q:bgPr></q:bg><q:spTree><q:nvGrpSpPr><q:cNvPr id="1" name=""/><q:cNvGrpSpPr/><q:nvPr/></q:nvGrpSpPr><q:grpSpPr/>{body}</q:spTree></q:cSld></q:sld>"#
        ),
        outer,
    ))
}

const SMALLEST_DECK_SIDE: f64 = 96.0;

fn build_deck(archive: &mut Archive, slides: &[String], links: &[Rel]) -> Option<Vec<u8>> {
    // 全図形が収まる共通のスライド寸法を、各スライドのext最大値から決める。
    let mut width = SMALLEST_DECK_SIDE;
    let mut height = SMALLEST_DECK_SIDE;
    for slide in slides {
        let doc = Document::parse(slide).ok()?;
        let xfrm = doc.descendants().find(|n| n.tag_name().name() == "xfrm")?;
        let (off, ext) = (child(xfrm, "off")?, child(xfrm, "ext")?);
        width = width.max((attr(off, "x") * 2.0 + attr(ext, "cx")) / EMU);
        height = height.max((attr(off, "y") * 2.0 + attr(ext, "cy")) / EMU);
    }
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Stored);
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut put = |name: &str, bytes: &[u8]| -> Option<()> {
        out.start_file(name, options).ok()?;
        out.write_all(bytes).ok()
    };
    let head = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
    let rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let rels_open = format!(
        r#"{head}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#
    );
    let ns = format!(r#"xmlns:a="{A_NS}" xmlns:r="{R_NS}" xmlns:p="{P_NS}""#);
    let ct = "application/vnd.openxmlformats-officedocument";
    let mut types = format!(
        r#"{head}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Default Extension="jpeg" ContentType="image/jpeg"/><Default Extension="jpg" ContentType="image/jpeg"/><Default Extension="gif" ContentType="image/gif"/><Default Extension="emf" ContentType="image/x-emf"/><Default Extension="wmf" ContentType="image/x-wmf"/><Default Extension="svg" ContentType="image/svg+xml"/><Override PartName="/ppt/presentation.xml" ContentType="{ct}.presentationml.presentation.main+xml"/><Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="{ct}.presentationml.slideMaster+xml"/><Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="{ct}.presentationml.slideLayout+xml"/><Override PartName="/ppt/theme/theme1.xml" ContentType="{ct}.theme+xml"/>"#
    );
    let mut ids = String::new();
    let mut deck_rels = format!(
        r#"{rels_open}<Relationship Id="rId1" Type="{rel}/slideMaster" Target="slideMasters/slideMaster1.xml"/><Relationship Id="rId2" Type="{rel}/theme" Target="theme/theme1.xml"/>"#
    );
    let mut slide_rels = format!(
        r#"{rels_open}<Relationship Id="rLayout" Type="{rel}/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>"#
    );
    let mut media = HashSet::new();
    for link in links.iter().filter(|l| l.kind == "image" && !l.external) {
        let file = link.target.rsplit('/').next()?;
        slide_rels.push_str(&format!(
            r#"<Relationship Id="{}" Type="{rel}/image" Target="../media/{file}"/>"#,
            link.id
        ));
        if media.insert(link.target.clone()) {
            let mut bytes = Vec::new();
            if let Ok(entry) = archive.by_name(&link.target) {
                entry.take(64 << 20).read_to_end(&mut bytes).ok()?;
                put(&format!("ppt/media/{file}"), &bytes)?;
            }
        }
    }
    slide_rels.push_str("</Relationships>");
    for (i, slide) in slides.iter().enumerate() {
        let n = i + 1;
        put(&format!("ppt/slides/slide{n}.xml"), slide.as_bytes())?;
        put(&format!("ppt/slides/_rels/slide{n}.xml.rels"), slide_rels.as_bytes())?;
        types.push_str(&format!(r#"<Override PartName="/ppt/slides/slide{n}.xml" ContentType="{ct}.presentationml.slide+xml"/>"#));
        ids.push_str(&format!(r#"<p:sldId id="{}" r:id="rIdS{n}"/>"#, 256 + i));
        deck_rels.push_str(&format!(r#"<Relationship Id="rIdS{n}" Type="{rel}/slide" Target="slides/slide{n}.xml"/>"#));
    }
    types.push_str("</Types>");
    deck_rels.push_str("</Relationships>");
    let theme = read_text(archive, "xl/theme/theme1.xml")
        .unwrap_or_else(|| include_str!("default_theme.xml").to_owned());
    // Excelの図形の既定文字サイズは11pt(PowerPointは18pt)
    let level = r#"<a:lvl1pPr><a:defRPr sz="1100"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/></a:defRPr></a:lvl1pPr>"#;
    let tree = r#"<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld>"#;
    let emu = |v: f64| (v * EMU).ceil() as i64;
    put("[Content_Types].xml", types.as_bytes())?;
    put("_rels/.rels", format!(r#"{rels_open}<Relationship Id="rId1" Type="{rel}/officeDocument" Target="ppt/presentation.xml"/></Relationships>"#).as_bytes())?;
    put("ppt/presentation.xml", format!(r#"{head}<p:presentation {ns}><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst><p:sldIdLst>{ids}</p:sldIdLst><p:sldSz cx="{}" cy="{}"/><p:notesSz cx="6858000" cy="9144000"/><p:defaultTextStyle>{level}</p:defaultTextStyle></p:presentation>"#, emu(width), emu(height)).as_bytes())?;
    put("ppt/_rels/presentation.xml.rels", deck_rels.as_bytes())?;
    put("ppt/theme/theme1.xml", theme.as_bytes())?;
    put("ppt/slideMasters/slideMaster1.xml", format!(r#"{head}<p:sldMaster {ns}>{tree}<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst><p:txStyles><p:titleStyle/><p:bodyStyle/><p:otherStyle>{level}</p:otherStyle></p:txStyles></p:sldMaster>"#).as_bytes())?;
    put("ppt/slideMasters/_rels/slideMaster1.xml.rels", format!(r#"{rels_open}<Relationship Id="rId1" Type="{rel}/slideLayout" Target="../slideLayouts/slideLayout1.xml"/><Relationship Id="rId2" Type="{rel}/theme" Target="../theme/theme1.xml"/></Relationships>"#).as_bytes())?;
    put("ppt/slideLayouts/slideLayout1.xml", format!(r#"{head}<p:sldLayout {ns} type="blank">{tree}</p:sldLayout>"#).as_bytes())?;
    put("ppt/slideLayouts/_rels/slideLayout1.xml.rels", format!(r#"{rels_open}<Relationship Id="rId1" Type="{rel}/slideMaster" Target="../slideMasters/slideMaster1.xml"/></Relationships>"#).as_bytes())?;
    Some(out.finish().ok()?.into_inner())
}
