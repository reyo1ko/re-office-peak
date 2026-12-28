//! 旧形式・パスワード付き・PDF の見本(tests/fixtures、scripts/make_fixtures.ps1 で作成)を
//! 実際に開いて描けることを確かめる。パスワードはすべて「peek」。

use std::path::PathBuf;

use office_render::engine::{
    self, Document, Job, Meta, OpenError, SheetView, open_document_with_password, render,
};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

fn open(name: &str, password: Option<&str>) -> Result<(Document, Meta), OpenError> {
    engine::use_system_fonts();
    open_document_with_password(&fixture(name), password)
}

/// 白くない画素の割合。何かが描かれていることを確かめる。
fn inked(document: &Document, job: Job) -> f64 {
    let (image, _, _) = render(document, job).expect("描画できない");
    assert!(image.width > 0 && image.height > 0);
    let dark = image.rgba.chunks(4).filter(|p| p[0] < 200 || p[1] < 200 || p[2] < 200).count();
    dark as f64 / (image.width * image.height) as f64
}

fn slide(index: usize) -> Job {
    Job::Slide { index, scale: 1.0 }
}

#[test]
fn old_excel_opens_with_its_sheets() {
    let (document, meta) = open("book.xls", None).unwrap();
    let Meta::Book { sheets, active } = meta else { panic!("ブックとして開けていない") };
    let names: Vec<_> = sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["売上", "メモ"]);
    assert_eq!(active, 0);
    let view = SheetView { sheet: 0, x: 0.0, y: 0.0, width: 400.0, height: 200.0, scale: 1.0 };
    assert!(inked(&document, Job::Sheet(view)) > 0.005);
}

#[test]
fn old_powerpoint_opens_with_its_slides() {
    let (document, meta) = open("deck.ppt", None).unwrap();
    let Meta::Deck { slides, width, height } = meta else { panic!("スライドとして開けていない") };
    assert_eq!(slides.len(), 2);
    assert!(width > height);
    assert!(inked(&document, slide(0)) > 0.002);
    assert!(inked(&document, slide(1)) > 0.01);
}

#[test]
fn locked_excel_asks_for_the_password() {
    let error = open("locked.xlsx", None).err().unwrap();
    assert!(error.needs_password, "{}", error.message);
    assert_eq!(error.message, "パスワードがかかっています");
    let error = open("locked.xlsx", Some("wrong")).err().unwrap();
    assert!(error.needs_password);
    assert_eq!(error.message, "パスワードが違います");
    let (_, meta) = open("locked.xlsx", Some("peek")).unwrap();
    assert!(matches!(meta, Meta::Book { ref sheets, .. } if sheets.len() == 2));
}

#[test]
fn locked_powerpoint_opens_with_the_password() {
    assert!(open("locked.pptx", None).err().unwrap().needs_password);
    let (document, meta) = open("locked.pptx", Some("peek")).unwrap();
    assert!(matches!(meta, Meta::Deck { ref slides, .. } if slides.len() == 2));
    assert!(inked(&document, slide(1)) > 0.01);
}

#[test]
fn locked_old_excel_is_reported_as_unsupported() {
    let error = open("locked.xls", Some("peek")).err().unwrap();
    assert!(!error.needs_password);
    assert!(error.message.contains("対応していません"), "{}", error.message);
}

#[test]
fn pdf_pages_open_as_slides() {
    let (document, meta) = open("doc.pdf", None).unwrap();
    let Meta::Deck { slides, width, height } = meta else { panic!("ページとして開けていない") };
    assert_eq!(slides.len(), 2);
    // A4縦: 595 x 842pt = 793 x 1123px
    assert!((width - 793.3).abs() < 1.0 && (height - 1122.7).abs() < 1.0, "{width} x {height}");
    assert!(inked(&document, slide(0)) > 0.001);
    let (image, _, _) = render(&document, Job::Slide { index: 1, scale: 0.5 }).unwrap();
    assert!(image.width.abs_diff(397) <= 1 && image.height.abs_diff(561) <= 1, "{} x {}", image.width, image.height);
    assert!(render(&document, slide(2)).is_err());
}

#[test]
fn locked_pdf_opens_with_the_password() {
    let error = open("locked.pdf", None).err().unwrap();
    assert!(error.needs_password);
    assert_eq!(open("locked.pdf", Some("nope")).err().unwrap().message, "パスワードが違います");
    let (document, _) = open("locked.pdf", Some("peek")).unwrap();
    let (image, _, _) = render(&document, slide(0)).unwrap();
    // 左上寄りの緑の四角(72,600 から 300x120pt)の中ほど
    let (x, y) = (200 * image.width / 595, (842 - 660) * image.height / 842);
    let p = &image.rgba[(y * image.width + x) * 4..][..4];
    // 塗りの色は 0.11 0.43 0.33 = (28, 110, 84)
    let near = |a: u8, b: u8| a.abs_diff(b) <= 3;
    assert!(near(p[0], 28) && near(p[1], 110) && near(p[2], 84), "塗りの色ではない: {p:?}");
}
