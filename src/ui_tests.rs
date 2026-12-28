//! 窓を出さずに、画面の操作(ドロップ・キー・ホイール・クリック)を確かめる。
//!
//! egui_kittest で本物の `App` を動かし、入力を送って状態を調べる。画面は一切使わない。
//! 環境変数 `OFFICE_PEEK_SHOTS` に既存のフォルダを指定すると、各場面の画面を GPU で
//! 描いて PNG で書き出す(これも画面には出ない)。
//! 試すファイルは、仕様書に全ソースを収められるよう、テストの中でコードから作る。
//! ただし旧形式・パスワード付き・PDF は Office で作った見本を使う
//! (crates/office-render/tests/fixtures、scripts/make_fixtures.ps1 で作り直せる)。

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use eframe::egui::{self, Event, Key, Modifiers, MouseWheelUnit, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use super::{App, View};

// ------------------------------------------------------------ 試すファイル

const H: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PR: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const CT: &str = "application/vnd.openxmlformats-officedocument";

fn write_zip(path: &Path, parts: &[(&str, String)]) {
    let mut zip = zip::ZipWriter::new(File::create(path).unwrap());
    for (name, body) in parts {
        zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
}

/// 表示シート2枚と非表示シート1枚。1枚目は固定枠と、固定枠をまたぐ結合セルの表題。
fn write_book(path: &Path) {
    let columns: Vec<String> = (1..=20).map(super::column_name).collect();
    let cells = |r: u32, label: &str| -> String {
        columns
            .iter()
            .map(|c| format!(r#"<c r="{c}{r}" t="inlineStr"><is><t>{label}{c}{r}</t></is></c>"#))
            .collect()
    };
    let text = |r: &str, t: &str| format!(r#"<c r="{r}" t="inlineStr"><is><t>{t}</t></is></c>"#);
    let sheet = |pane: &str, rows: String, merges: &str| {
        format!(
            r#"{H}<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="{R}"><sheetViews><sheetView workbookViewId="0">{pane}</sheetView></sheetViews><sheetData>{rows}</sheetData>{merges}</worksheet>"#
        )
    };
    let first: String = std::iter::once(format!(r#"<row r="1">{}</row>"#, text("A1", "固定枠をまたぐ表題(結合セル)テスト")))
        .chain((3..=80).map(|r| format!(r#"<row r="{r}">{}</row>"#, cells(r, "一"))))
        .collect();
    let second: String = std::iter::once(format!(r#"<row r="1">{}</row>"#, text("A1", "2枚目のシート")))
        .chain((3..=30).map(|r| format!(r#"<row r="{r}">{}</row>"#, cells(r, "二"))))
        .collect();
    let types: String = (1..=3)
        .map(|n| format!(r#"<Override PartName="/xl/worksheets/sheet{n}.xml" ContentType="{CT}.spreadsheetml.worksheet+xml"/>"#))
        .collect();
    let links: String = (1..=3)
        .map(|n| format!(r#"<Relationship Id="rId{n}" Type="{R}/worksheet" Target="worksheets/sheet{n}.xml"/>"#))
        .collect();
    write_zip(
        path,
        &[
            ("[Content_Types].xml", format!(r#"{H}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="{CT}.spreadsheetml.sheet.main+xml"/>{types}</Types>"#)),
            ("_rels/.rels", format!(r#"{H}<Relationships xmlns="{PR}"><Relationship Id="rId1" Type="{R}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#)),
            ("xl/workbook.xml", format!(r#"{H}<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="{R}"><sheets><sheet name="1枚目" sheetId="1" r:id="rId1"/><sheet name="2枚目" sheetId="2" r:id="rId2"/><sheet name="隠し" sheetId="3" state="hidden" r:id="rId3"/></sheets></workbook>"#)),
            ("xl/_rels/workbook.xml.rels", format!(r#"{H}<Relationships xmlns="{PR}">{links}</Relationships>"#)),
            ("xl/worksheets/sheet1.xml", sheet(r#"<pane xSplit="1" ySplit="2" topLeftCell="B3" activePane="bottomRight" state="frozen"/>"#, first, r#"<mergeCells count="1"><mergeCell ref="A1:F1"/></mergeCells>"#)),
            ("xl/worksheets/sheet2.xml", sheet("", second, "")),
            ("xl/worksheets/sheet3.xml", sheet("", String::new(), "")),
        ],
    );
}

/// 2枚のスライド。2枚目は非表示。
fn write_deck(path: &Path) {
    let ns = format!(r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="{R}" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#);
    let tree = r#"<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>"#;
    let shape = |prst: &str, color: &str, text: &str| {
        format!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="s"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="2438400" y="1371600"/><a:ext cx="7315200" cy="4114800"/></a:xfrm><a:prstGeom prst="{prst}"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="{color}"/></a:solidFill></p:spPr><p:txBody><a:bodyPr anchor="ctr"/><a:p><a:pPr algn="ctr"/><a:r><a:rPr lang="ja-JP" sz="4000"><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill></a:rPr><a:t>{text}</a:t></a:r></a:p></p:txBody></p:sp>"#
        )
    };
    let slide = |hidden: &str, body: String| format!(r#"{H}<p:sld {ns}{hidden}><p:cSld><p:spTree>{tree}{body}</p:spTree></p:cSld></p:sld>"#);
    let layout_rel = format!(r#"{H}<Relationships xmlns="{PR}"><Relationship Id="rId1" Type="{R}/slideLayout" Target="../slideLayouts/slideLayout1.xml"/></Relationships>"#);
    let types: String = (1..=2)
        .map(|n| format!(r#"<Override PartName="/ppt/slides/slide{n}.xml" ContentType="{CT}.presentationml.slide+xml"/>"#))
        .collect();
    write_zip(
        path,
        &[
            ("[Content_Types].xml", format!(r#"{H}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/ppt/presentation.xml" ContentType="{CT}.presentationml.presentation.main+xml"/><Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="{CT}.presentationml.slideMaster+xml"/><Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="{CT}.presentationml.slideLayout+xml"/><Override PartName="/ppt/theme/theme1.xml" ContentType="{CT}.theme+xml"/>{types}</Types>"#)),
            ("_rels/.rels", format!(r#"{H}<Relationships xmlns="{PR}"><Relationship Id="rId1" Type="{R}/officeDocument" Target="ppt/presentation.xml"/></Relationships>"#)),
            ("ppt/presentation.xml", format!(r#"{H}<p:presentation {ns}><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst><p:sldIdLst><p:sldId id="256" r:id="rS1"/><p:sldId id="257" r:id="rS2"/></p:sldIdLst><p:sldSz cx="12192000" cy="6858000"/><p:notesSz cx="6858000" cy="9144000"/></p:presentation>"#)),
            ("ppt/_rels/presentation.xml.rels", format!(r#"{H}<Relationships xmlns="{PR}"><Relationship Id="rId1" Type="{R}/slideMaster" Target="slideMasters/slideMaster1.xml"/><Relationship Id="rId2" Type="{R}/theme" Target="theme/theme1.xml"/><Relationship Id="rS1" Type="{R}/slide" Target="slides/slide1.xml"/><Relationship Id="rS2" Type="{R}/slide" Target="slides/slide2.xml"/></Relationships>"#)),
            ("ppt/theme/theme1.xml", include_str!("../crates/office-render/src/default_theme.xml").to_owned()),
            ("ppt/slideMasters/slideMaster1.xml", format!(r#"{H}<p:sldMaster {ns}><p:cSld><p:spTree>{tree}</p:spTree></p:cSld><p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst></p:sldMaster>"#)),
            ("ppt/slideMasters/_rels/slideMaster1.xml.rels", format!(r#"{H}<Relationships xmlns="{PR}"><Relationship Id="rId1" Type="{R}/slideLayout" Target="../slideLayouts/slideLayout1.xml"/><Relationship Id="rId2" Type="{R}/theme" Target="../theme/theme1.xml"/></Relationships>"#)),
            ("ppt/slideLayouts/slideLayout1.xml", format!(r#"{H}<p:sldLayout {ns} type="blank"><p:cSld><p:spTree>{tree}</p:spTree></p:cSld></p:sldLayout>"#)),
            ("ppt/slideLayouts/_rels/slideLayout1.xml.rels", format!(r#"{H}<Relationships xmlns="{PR}"><Relationship Id="rId1" Type="{R}/slideMaster" Target="../slideMasters/slideMaster1.xml"/></Relationships>"#)),
            ("ppt/slides/slide1.xml", slide("", shape("flowChartMagneticDisk", "4F81BD", "1枚目(円柱)"))),
            ("ppt/slides/_rels/slide1.xml.rels", layout_rel.clone()),
            ("ppt/slides/slide2.xml", slide(r#" show="0""#, shape("ellipse", "C0504D", "2枚目(非表示)"))),
            ("ppt/slides/_rels/slide2.xml.rels", layout_rel),
        ],
    );
}

/// 試すファイルを置いたフォルダ。テストの実行ごとに1回だけ作る。
fn samples() -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("office-peek-ui-tests-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        write_book(&dir.join("book.xlsx"));
        write_deck(&dir.join("deck.pptx"));
        std::fs::write(dir.join("broken.xlsx"), b"not a zip file").unwrap();
        // 旧形式の入れ物の印だけがあり、中身は Excel でも PowerPoint でもない
        let mut legacy = vec![0xD0, 0xCF, 0x11, 0xE0];
        legacy.resize(512, 0);
        std::fs::write(dir.join("legacy.doc"), legacy).unwrap();
        write_zip(&dir.join("other.xlsx"), &[("readme.txt", "zip だが Office ではない".into())]);
        dir
    })
}

fn sample(name: &str) -> PathBuf {
    let made = samples().join(name);
    if made.exists() {
        return made;
    }
    // Office で作った見本。パスワードはすべて「peek」
    Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/office-render/tests/fixtures").join(name)
}

// ------------------------------------------------------------ 動かす道具

#[derive(Debug)]
struct Dropped(PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

fn shots() -> Option<PathBuf> {
    std::env::var_os("OFFICE_PEEK_SHOTS").map(PathBuf::from).filter(|p| p.is_dir())
}

fn start(path: Option<PathBuf>) -> Harness<'static, App> {
    // 実機と同じ大きさ・明るい配色にする(テスト用の土台は既定が暗い配色)
    let size = if path.is_some() { super::FULL_SIZE } else { super::COMPACT_SIZE };
    let mut builder = Harness::builder()
        .with_size(size)
        .with_pixels_per_point(1.0)
        .with_theme(egui::Theme::Light);
    if shots().is_some() {
        builder = builder.wgpu();
    }
    builder.build_eframe(move |cc| App::with_file(cc, path))
}

/// 描画スレッドの結果が画面に届き、表示が落ち着いたか。
fn settled(app: &App) -> bool {
    match &app.view {
        View::Loading => false,
        View::Book(book) => book.image.as_ref().is_some_and(|i| Some(i.view) == book.asked),
        View::Deck(deck) => {
            deck.thumbs.len() == deck.slides.len()
                && deck.asked.is_some_and(|(index, scale)| deck.large.get(&index).is_some_and(|s| s.scale == scale))
        }
        View::Empty | View::Failed(_) | View::Locked(_) => true,
    }
}

/// 送った入力を処理し、表示が落ち着くまで進める。
fn settle(h: &mut Harness<'_, App>) {
    let start = Instant::now();
    loop {
        h.step();
        if settled(h.state()) {
            h.step();
            if settled(h.state()) {
                return;
            }
        }
        assert!(start.elapsed() < Duration::from_secs(60), "表示が落ち着きません");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn shot(h: &mut Harness<'_, App>, name: &str) {
    let Some(dir) = shots() else {
        return;
    };
    let image = h.render().expect("画面を描けません");
    let file = File::create(dir.join(format!("{name}.png"))).unwrap();
    let mut encoder = png::Encoder::new(file, image.width(), image.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder.write_header().unwrap().write_image_data(image.as_raw()).unwrap();
}

fn drop_files(h: &mut Harness<'_, App>, names: &[&str]) {
    h.input_mut().dropped_files = names
        .iter()
        .map(|n| Arc::new(Dropped(sample(n))) as egui::DroppedFileHandle)
        .collect();
    settle(h);
}

fn press(h: &mut Harness<'_, App>, key: Key) {
    h.key_press(key);
    settle(h);
}

fn press_ctrl(h: &mut Harness<'_, App>, key: Key) {
    h.key_press_modifiers(Modifiers::COMMAND, key);
    settle(h);
}

/// Ctrl+ホイール。`delta` が正なら拡大。
fn ctrl_wheel(h: &mut Harness<'_, App>, at: Pos2, delta: f32) {
    h.hover_at(at);
    let wheel = Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, delta),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::COMMAND,
    };
    h.event_modifiers(wheel, Modifiers::COMMAND);
    settle(h);
}

fn wheel(h: &mut Harness<'_, App>, at: Pos2, delta: f32) {
    h.hover_at(at);
    h.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, delta),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    settle(h);
}

fn click(h: &mut Harness<'_, App>, at: Pos2) {
    h.hover_at(at);
    h.drag_at(at);
    h.drop_at(at);
    settle(h);
}

fn book<'h>(h: &'h Harness<'_, App>) -> &'h super::Book {
    match &h.state().view {
        View::Book(book) => book,
        _ => panic!("Excel を表示していません"),
    }
}

fn deck<'h>(h: &'h Harness<'_, App>) -> &'h super::Deck {
    match &h.state().view {
        View::Deck(deck) => deck,
        _ => panic!("PowerPoint を表示していません"),
    }
}

fn locked<'h>(h: &'h Harness<'_, App>) -> &'h super::Locked {
    match &h.state().view {
        View::Locked(locked) => locked,
        _ => panic!("パスワードの入力欄を出していません"),
    }
}

/// 入力欄にパスワードを打って Enter を押す。
fn enter_password(h: &mut Harness<'_, App>, password: &str) {
    h.event(Event::Text(password.into()));
    h.step();
    press(h, Key::Enter);
}

fn failed<'h>(h: &'h Harness<'_, App>) -> &'h str {
    match &h.state().view {
        View::Failed(message) => message,
        _ => panic!("エラー表示ではありません"),
    }
}

// ------------------------------------------------------------ テスト

fn window_size(h: &Harness<'_, App>) -> egui::Vec2 {
    h.ctx.viewport_rect().size()
}

/// 直前の画面でアプリが指定した窓のタイトル。
fn window_title(h: &Harness<'_, App>) -> Option<String> {
    h.output().viewport_output.get(&egui::ViewportId::ROOT)?.commands.iter().rev().find_map(|c| match c {
        egui::ViewportCommand::Title(title) => Some(title.clone()),
        _ => None,
    })
}

#[test]
fn drag_and_drop() {
    let mut h = start(None);
    settle(&mut h);
    assert!(matches!(h.state().view, View::Empty));
    assert_eq!(window_size(&h), super::COMPACT_SIZE);
    assert_eq!(window_title(&h).as_deref(), Some("reOfficePeak"));
    shot(&mut h, "01_idle");

    // 重ねている間は幕を出す
    h.input_mut().hovered_files = vec![egui::HoveredFile { path: Some(sample("book.xlsx")), ..Default::default() }];
    settle(&mut h);
    shot(&mut h, "02_hovering");
    h.input_mut().hovered_files.clear();

    // 開けなかったときは小さな窓のまま
    drop_files(&mut h, &["broken.xlsx"]);
    assert_eq!(window_size(&h), super::COMPACT_SIZE);
    shot(&mut h, "03_error_compact");

    // 開いたら大きな窓に広げる
    drop_files(&mut h, &["book.xlsx"]);
    assert_eq!(book(&h).sheets.len(), 3);
    assert_eq!(h.state().title, "book.xlsx");
    assert_eq!(window_size(&h), super::FULL_SIZE);
    assert!(!h.state().compact);
    assert_eq!(window_title(&h).as_deref(), Some("book.xlsx - reOfficePeak"));

    // 表示中の資料を置き換える
    drop_files(&mut h, &["deck.pptx"]);
    assert_eq!(deck(&h).slides.len(), 2);

    // 複数なら最初の1つだけ
    drop_files(&mut h, &["broken.xlsx", "book.xlsx"]);
    assert_eq!(failed(&h), "Excel / PowerPoint / PDF のファイルではないか、壊れています");
    assert_eq!(h.state().title, "broken.xlsx");

    // エラーの後でも開ける
    drop_files(&mut h, &["book.xlsx"]);
    assert_eq!(book(&h).active, 0);
}

#[test]
fn error_messages() {
    for (name, expected) in [
        ("broken.xlsx", "Excel / PowerPoint / PDF のファイルではないか、壊れています"),
        ("legacy.doc", "Excel / PowerPoint / PDF のファイルではないか、壊れています"),
        ("other.xlsx", "対応しているのは Excel(.xlsx / .xls)、PowerPoint(.pptx / .ppt)、PDF です"),
    ] {
        let mut h = start(Some(sample(name)));
        settle(&mut h);
        assert_eq!(failed(&h), expected, "{name}");
    }
    let mut h = start(Some(sample("locked.xls")));
    settle(&mut h);
    assert!(failed(&h).starts_with("パスワード付きの旧形式 Excel(.xls)には対応していません"));
    shot(&mut h, "04_error_locked_xls");
}

#[test]
fn passwords() {
    // 待ち受けの小さな窓にパスワード付きのファイルを落とす
    let mut h = start(None);
    settle(&mut h);
    drop_files(&mut h, &["locked.xlsx"]);
    assert_eq!(locked(&h).reason, "パスワードがかかっています");
    assert_eq!(window_size(&h), super::COMPACT_SIZE);
    shot(&mut h, "05_password_compact");

    // 違うパスワードなら、もう一度聞く(打った文字は残さない)
    enter_password(&mut h, "nope");
    assert_eq!(locked(&h).reason, "パスワードが違います");
    assert!(locked(&h).password.is_empty());
    shot(&mut h, "06_password_wrong");

    // 空のまま Enter では何もしない
    press(&mut h, Key::Enter);
    assert_eq!(locked(&h).reason, "パスワードが違います");

    // 正しいパスワードで開き、窓を広げる
    enter_password(&mut h, "peek");
    assert_eq!(book(&h).sheets.len(), 2);
    assert_eq!(window_size(&h), super::FULL_SIZE);

    // 大きな窓では「開く」ボタンでも開ける
    drop_files(&mut h, &["locked.pptx"]);
    assert_eq!(locked(&h).reason, "パスワードがかかっています");
    shot(&mut h, "07_password_full");
    h.event(Event::Text("peek".into()));
    h.step();
    h.get_by_label("開く").click();
    settle(&mut h);
    assert_eq!(deck(&h).slides.len(), 2);
}

#[test]
fn legacy_files_and_pdf() {
    let mut h = start(Some(sample("book.xls")));
    settle(&mut h);
    let names: Vec<_> = book(&h).sheets.iter().map(|s| s.name.clone()).collect();
    assert_eq!(names, ["売上", "メモ"]);
    shot(&mut h, "30_xls");

    drop_files(&mut h, &["deck.ppt"]);
    assert_eq!(deck(&h).slides.len(), 2);
    press(&mut h, Key::ArrowRight);
    assert_eq!(deck(&h).index, 1);
    shot(&mut h, "31_ppt");

    // PDF はページをスライドのように送る。A4縦
    drop_files(&mut h, &["doc.pdf"]);
    let size = deck(&h).size;
    assert!(size.y > size.x * 1.4, "{size:?}");
    assert_eq!(deck(&h).slides.len(), 2);
    shot(&mut h, "32_pdf");
    press(&mut h, Key::End);
    assert_eq!(deck(&h).index, 1);
    assert!(deck(&h).odd_sizes.is_empty());

    drop_files(&mut h, &["locked.pdf"]);
    enter_password(&mut h, "peek");
    assert_eq!(deck(&h).slides.len(), 1);
    shot(&mut h, "33_locked_pdf");
}

#[test]
fn excel_sheets_and_keys() {
    let mut h = start(Some(sample("book.xlsx")));
    settle(&mut h);
    let names: Vec<_> = book(&h).sheets.iter().map(|s| s.name.clone()).collect();
    // 非表示シートは空名にしてタブに出さない
    assert_eq!(names, ["1枚目", "2枚目", ""]);
    assert!(h.query_by_label("隠し").is_none());
    shot(&mut h, "10_sheet1");

    // シートごとに位置を覚える
    press(&mut h, Key::PageDown);
    let page = book(&h).scroll[0].y;
    assert!(page > 0.0);

    press_ctrl(&mut h, Key::PageDown);
    assert_eq!(book(&h).active, 1);
    assert_eq!(book(&h).scroll[1], egui::Vec2::ZERO);
    shot(&mut h, "11_ctrl_pagedown_sheet2");

    // 最後の表示シート。非表示シートには進まない
    press_ctrl(&mut h, Key::PageDown);
    assert_eq!(book(&h).active, 1);

    press_ctrl(&mut h, Key::PageUp);
    assert_eq!(book(&h).active, 0);
    assert_eq!(book(&h).scroll[0].y, page);
    press_ctrl(&mut h, Key::PageUp);
    assert_eq!(book(&h).active, 0);

    // タブのクリックでも切り替わる
    h.get_by_label("2枚目").click();
    settle(&mut h);
    assert_eq!(book(&h).active, 1);
    h.get_by_label("1枚目").click();
    settle(&mut h);
    assert_eq!(book(&h).active, 0);

    // 矢印は縦40・横80
    press(&mut h, Key::ArrowDown);
    assert_eq!(book(&h).scroll[0].y, page + 40.0);
    press(&mut h, Key::ArrowRight);
    assert_eq!(book(&h).scroll[0].x, 80.0);
    shot(&mut h, "12_scrolled_frozen");
    press(&mut h, Key::Home);
    assert_eq!(book(&h).scroll[0].x, 0.0);

    press_ctrl(&mut h, Key::End);
    let end = book(&h).scroll[0];
    assert!(end.x > 0.0 && end.y > page);
    press_ctrl(&mut h, Key::Home);
    assert_eq!(book(&h).scroll[0], egui::Vec2::ZERO);

    // ＋ボタン、Ctrl+ホイール、Ctrl+0
    h.get_by_label("＋").click();
    settle(&mut h);
    assert_eq!(book(&h).zoom, 1.25);
    ctrl_wheel(&mut h, pos2(600.0, 400.0), 200.0);
    let zoomed = book(&h).zoom;
    assert!(zoomed > 1.25 && zoomed <= 3.0, "Ctrl+ホイールで拡大しません: {zoomed}");
    shot(&mut h, "13_zoomed");
    press_ctrl(&mut h, Key::Num0);
    assert_eq!(book(&h).zoom, 1.0);
}

#[test]
fn powerpoint_keys() {
    let mut h = start(Some(sample("deck.pptx")));
    settle(&mut h);
    assert!(deck(&h).slides[1].hidden);
    assert_eq!(deck(&h).zoom, None);
    shot(&mut h, "20_deck");

    for (key, index) in [
        (Key::ArrowRight, 1),
        (Key::ArrowLeft, 0),
        (Key::ArrowDown, 1),
        (Key::ArrowUp, 0),
        (Key::PageDown, 1),
        (Key::PageUp, 0),
        (Key::Space, 1),
        (Key::Backspace, 0),
        (Key::Enter, 1),
        (Key::Home, 0),
        (Key::End, 1),
    ] {
        press(&mut h, key);
        assert_eq!(deck(&h).index, index, "{key:?}");
    }
    shot(&mut h, "21_hidden_slide");
    press(&mut h, Key::Home);

    // 収まっているときはホイールでページ送り
    wheel(&mut h, pos2(700.0, 400.0), -120.0);
    assert_eq!(deck(&h).index, 1);
    wheel(&mut h, pos2(700.0, 400.0), 120.0);
    assert_eq!(deck(&h).index, 0);

    // 全画面: F5 → クリックで次へ → Esc
    press(&mut h, Key::F5);
    assert!(deck(&h).full);
    shot(&mut h, "22_fullscreen");
    click(&mut h, pos2(640.0, 410.0));
    assert_eq!(deck(&h).index, 1);
    press(&mut h, Key::Escape);
    assert!(!deck(&h).full);
    press(&mut h, Key::Escape);
    assert!(!deck(&h).full);
    press(&mut h, Key::F11);
    assert!(deck(&h).full);
    press(&mut h, Key::F11);
    assert!(!deck(&h).full);

    // Ctrl+ホイールで拡大、Ctrl+0 で画面に合わせる
    ctrl_wheel(&mut h, pos2(700.0, 400.0), 200.0);
    assert!(deck(&h).zoom.is_some(), "Ctrl+ホイールで拡大しません");
    shot(&mut h, "23_zoomed");
    press_ctrl(&mut h, Key::Num0);
    assert_eq!(deck(&h).zoom, None);
}
