//! ファイルの読み込みと描画を担当するワーカースレッド。
//! 画面スレッドを止めないよう、重い処理はすべてここで行う。

use std::collections::VecDeque;
use std::io::Cursor;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, OnceLock, PoisonError};

use betteroffice_pptx as pptx;
use betteroffice_xlsx as xlsx;

use crate::drawings::{Archive, Parts, SheetShapes};
use crate::fonts::SystemFonts;
#[cfg(feature = "pdf")]
use crate::pdf::PdfDocument;

/// 1スライド/1画面あたりの描画上限(各辺px)。
const MAX_SIDE: f32 = 4096.0;

/// RGBA8。
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct SheetMeta {
    pub name: String,
    pub width: f32,
    pub height: f32,
    pub scroll: (f32, f32),
    /// 固定枠(ウィンドウ枠の固定)の幅と高さ(シートpx)。
    pub frozen: (f32, f32),
    /// 画面の再現で欠けるもの。
    pub notes: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct SlideMeta {
    pub hidden: bool,
}

#[derive(Clone, Debug)]
pub enum Meta {
    Book { sheets: Vec<SheetMeta>, active: usize },
    Deck { slides: Vec<SlideMeta>, width: f32, height: f32 },
}

/// 表示中の行・列。`offset` は画像左上からの位置(シートpx)。
#[derive(Clone, Debug, Default)]
pub struct Tracks {
    pub rows: Vec<(u32, f32, f32)>,
    pub cols: Vec<(u32, f32, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetView {
    pub sheet: usize,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub scale: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Job {
    Sheet(SheetView),
    Slide { index: usize, scale: f32 },
}

pub enum Event {
    Opened { path: PathBuf, meta: Meta },
    /// `needs_password` はパスワードを入れれば開けるかもしれないとき(入力欄を出す)。
    OpenFailed { path: PathBuf, message: String, needs_password: bool },
    Rendered { job: Job, image: Image, tracks: Tracks, notes: Vec<String> },
    RenderFailed { job: Job, message: String },
}

#[derive(Default)]
struct Pending {
    open: Option<(u64, PathBuf, Option<String>)>,
    close: bool,
    /// 最新の要求だけを残す。スクロール中の古い要求は描かずに捨てる。
    main: Option<(u64, Job)>,
    idle: VecDeque<(u64, Job)>,
    quit: bool,
}

pub struct Engine {
    pending: Arc<(Mutex<Pending>, Condvar)>,
    pub events: Receiver<(u64, Event)>,
    generation: u64,
}

impl Engine {
    pub fn start(wake: impl Fn() + Send + 'static) -> Self {
        let pending = Arc::new((Mutex::new(Pending::default()), Condvar::new()));
        let (tx, events) = channel();
        let shared = pending.clone();
        std::thread::Builder::new()
            .name("render".into())
            // 入れ子の深い図形でもスタックが尽きないように
            .stack_size(64 * 1024 * 1024)
            .spawn(move || worker(&shared, &tx, &wake))
            .expect("描画スレッドを開始できません");
        Self { pending, events, generation: 0 }
    }

    fn post(&self, change: impl FnOnce(&mut Pending)) {
        let mut pending = self.pending.0.lock().unwrap_or_else(PoisonError::into_inner);
        change(&mut pending);
        self.pending.1.notify_one();
    }

    pub fn open(&mut self, path: PathBuf) {
        self.open_with(path, None);
    }

    /// パスワード付きのファイルを、そのパスワードで開く。
    pub fn open_with_password(&mut self, path: PathBuf, password: String) {
        self.open_with(path, Some(password));
    }

    fn open_with(&mut self, path: PathBuf, password: Option<String>) {
        self.generation += 1;
        let generation = self.generation;
        self.post(|p| {
            p.open = Some((generation, path, password));
            p.main = None;
            p.idle.clear();
        });
    }

    /// 開いている資料を閉じて、メモリを空ける。以前の要求の結果は `is_current` が偽になる。
    pub fn close(&mut self) {
        self.generation += 1;
        self.post(|p| {
            p.close = true;
            p.open = None;
            p.main = None;
            p.idle.clear();
        });
    }

    pub fn render(&self, job: Job) {
        let generation = self.generation;
        self.post(|p| p.main = Some((generation, job)));
    }

    /// 手が空いたときに描く(サムネイルや先読み)。
    pub fn render_idle(&self, job: Job) {
        let generation = self.generation;
        self.post(|p| {
            if !p.idle.iter().any(|(_, known)| *known == job) {
                p.idle.push_back((generation, job));
            }
        });
    }

    pub fn is_current(&self, generation: u64) -> bool {
        self.generation == generation
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.post(|p| p.quit = true);
    }
}

pub struct Book {
    workbook: xlsx::Workbook,
    shapes: Vec<SheetShapes>,
    frozen: Vec<(f32, f32)>,
    /// シートごとの結合セルの範囲(シートpx: 左, 上, 右, 下)
    merges: Vec<Vec<[f32; 4]>>,
}

pub enum Document {
    Book(Box<Book>),
    Deck(Box<pptx::Presentation>),
    /// PDF はページをスライドとして見せる(`Meta::Deck`)。
    #[cfg(feature = "pdf")]
    Pdf(Box<PdfDocument>),
}

fn worker(shared: &(Mutex<Pending>, Condvar), tx: &Sender<(u64, Event)>, wake: &dyn Fn()) {
    use_system_fonts();
    let mut document: Option<Document> = None;
    let mut generation = 0;
    loop {
        let (open, job) = {
            let mut pending = shared.0.lock().unwrap_or_else(PoisonError::into_inner);
            loop {
                if pending.quit {
                    return;
                }
                if std::mem::take(&mut pending.close) {
                    document = None;
                }
                if let Some(path) = pending.open.take() {
                    break (Some(path), None);
                }
                if let Some(job) = pending.main.take().or_else(|| pending.idle.pop_front()) {
                    break (None, Some(job));
                }
                pending = shared.1.wait(pending).unwrap_or_else(PoisonError::into_inner);
            }
        };
        let event = if let Some((opened, path, password)) = open {
            generation = opened;
            document = None;
            let result = catch_unwind(AssertUnwindSafe(|| open_document_with_password(&path, password.as_deref())))
                .unwrap_or_else(|_| Err(OpenError::from("このファイルの処理中に内部エラーが起きました".to_string())));
            match result {
                Ok((opened, meta)) => {
                    document = Some(opened);
                    Event::Opened { path, meta }
                }
                Err(e) => Event::OpenFailed { path, message: e.message, needs_password: e.needs_password },
            }
        } else if let (Some((_, job)), Some(document)) = (job, &document) {
            match guarded(|| render(document, job)) {
                Ok((image, tracks, notes)) => Event::Rendered { job, image, tracks, notes },
                Err(message) => Event::RenderFailed { job, message },
            }
        } else {
            continue;
        };
        if tx.send((generation, event)).is_err() {
            return;
        }
        wake();
    }
}

/// 描画エンジンの既定フォントを、このPCのフォントにする。ファイルを開く前に呼ぶ。
pub fn use_system_fonts() {
    let source = pptx::fonts::FontSource::Provider(system_fonts());
    // 2回目以降の呼び出しは無視される(最初の設定のまま)。
    let _ = pptx::fonts::set_default_font_source(source);
}

/// このPCのフォントの一覧。最初に使うときに一度だけ調べる。
fn system_fonts() -> Arc<SystemFonts> {
    static FONTS: OnceLock<Arc<SystemFonts>> = OnceLock::new();
    FONTS.get_or_init(|| Arc::new(SystemFonts::scan())).clone()
}

/// 壊れたファイルでエンジンがpanicしても、アプリは落とさずメッセージにする。
fn guarded<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(work))
        .unwrap_or_else(|_| Err("このファイルの処理中に内部エラーが起きました".into()))
}

/// 開けなかった理由。
#[derive(Debug)]
pub struct OpenError {
    pub message: String,
    /// パスワードを入れれば開けるかもしれない。
    pub needs_password: bool,
}

impl From<String> for OpenError {
    fn from(message: String) -> Self {
        Self { message, needs_password: false }
    }
}

impl From<&str> for OpenError {
    fn from(message: &str) -> Self {
        message.to_string().into()
    }
}

/// 旧形式(.xls / .ppt)とパスワード付きの Office ファイルの入れ物(複合ファイル)の印。
const COMPOUND: [u8; 4] = [0xD0, 0xCF, 0x11, 0xE0];

const NOT_SUPPORTED: &str = "Excel / PowerPoint / PDF のファイルではないか、壊れています";

/// 読み取り専用で保存された Office ファイルに使われる既定のパスワード。
/// パスワードが渡されていないときに黙って試す。
#[cfg(feature = "legacy")]
const DEFAULT_PASSWORD: &str = "VelvetSweatshop";

pub fn open_document(path: &Path) -> Result<(Document, Meta), String> {
    open_document_with_password(path, None).map_err(|e| e.message)
}

/// パスワード付きのファイルも開ける `open_document`。
pub fn open_document_with_password(path: &Path, password: Option<&str>) -> Result<(Document, Meta), OpenError> {
    let bytes = std::fs::read(path).map_err(|e| format!("ファイルを読めません: {e}"))?;
    // 先頭に余計なものが付いた PDF もあるので、最初の1KBの中を探す
    if bytes[..bytes.len().min(1024)].windows(5).any(|w| w == b"%PDF-") {
        return open_pdf(bytes, password);
    }
    if bytes.starts_with(&COMPOUND) {
        return open_compound(&bytes, password);
    }
    Ok(open_package(&bytes)?)
}

/// .xlsx / .pptx(zip)を開く。
fn open_package(bytes: &[u8]) -> Result<(Document, Meta), String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|_| NOT_SUPPORTED.to_string())?;
    if archive.file_names().any(|n| n.starts_with("xl/")) {
        open_book(bytes, &mut archive)
    } else if archive.file_names().any(|n| n.starts_with("ppt/")) {
        let copy = crate::drawings::familiar_deck(&mut archive);
        open_deck(copy.as_deref().unwrap_or(bytes))
    } else {
        Err("対応しているのは Excel(.xlsx / .xls)、PowerPoint(.pptx / .ppt)、PDF です".into())
    }
}

#[cfg(feature = "legacy")]
/// パスワード付きの .xlsx / .pptx と、旧形式の .xls / .ppt を開く。
/// 旧形式は .xlsx / .pptx に直してから、いつもの道筋で開く。
fn open_compound(bytes: &[u8], password: Option<&str>) -> Result<(Document, Meta), OpenError> {
    use gridcraft_xlsx::Format;
    match gridcraft_xlsx::sniff(bytes) {
        Format::Encrypted => {
            let plain = unlock(bytes, password)?;
            if plain.starts_with(&COMPOUND) {
                return Err("暗号を解いた中身が読めません".into());
            }
            Ok(open_package(&plain)?)
        }
        Format::Xls => {
            let (book, _) = gridcraft_xlsx::read_xls(bytes).map_err(|e| {
                if e.to_string().contains("password-protected") {
                    "パスワード付きの旧形式 Excel(.xls)には対応していません。Excel で .xlsx に保存し直すと開けます"
                        .to_string()
                } else {
                    format!("旧形式の Excel ファイル(.xls)を開けません: {e}")
                }
            })?;
            let converted = gridcraft_xlsx::write_xlsx(&book)
                .map_err(|e| format!("旧形式の Excel ファイル(.xls)を変換できません: {e}"))?;
            Ok(open_package(&converted)?)
        }
        _ if ppt::sniff(bytes) => {
            let deck = ppt::import(bytes).map_err(|e| match e {
                ppt::PptError::Encrypted => {
                    "パスワード付きの旧形式 PowerPoint(.ppt)には対応していません。PowerPoint で .pptx に保存し直すと開けます"
                        .to_string()
                }
                ppt::PptError::TooOld => "PowerPoint 95 以前のファイルには対応していません".to_string(),
                e => format!("旧形式の PowerPoint ファイル(.ppt)を開けません: {e}"),
            })?;
            let converted = deckcraft_pptx::export(&deck)
                .map_err(|e| format!("旧形式の PowerPoint ファイル(.ppt)を変換できません: {e}"))?;
            Ok(open_package(&converted)?)
        }
        // Word(.doc)などの旧形式や、壊れたファイル
        _ => Err(NOT_SUPPORTED.into()),
    }
}

#[cfg(feature = "legacy")]
/// パスワード付きの .xlsx / .pptx の暗号を解く。
fn unlock(bytes: &[u8], password: Option<&str>) -> Result<Vec<u8>, OpenError> {
    use gridcraft_xlsx::DecryptError;
    match gridcraft_xlsx::decrypt(bytes, password.unwrap_or(DEFAULT_PASSWORD)) {
        Ok(plain) => Ok(plain),
        Err(DecryptError::WrongPassword) => Err(OpenError {
            message: if password.is_some() { "パスワードが違います" } else { "パスワードがかかっています" }.into(),
            needs_password: true,
        }),
        Err(DecryptError::Unsupported(scheme)) => {
            Err(format!("このファイルの暗号化方式({scheme})には対応していません").into())
        }
        Err(e) => Err(format!("暗号化されたファイルが壊れています: {e}").into()),
    }
}

#[cfg(feature = "pdf")]
fn open_pdf(bytes: Vec<u8>, password: Option<&str>) -> Result<(Document, Meta), OpenError> {
    let pdf = PdfDocument::open(bytes, password, system_fonts())
        .map_err(|e| OpenError { message: e.message, needs_password: e.locked })?;
    let slides = vec![SlideMeta { hidden: false }; pdf.pages()];
    // ページの大きさがまちまちでも、全体の縦横比は1ページ目に合わせる
    let (width, height) = pdf.page_size(0).unwrap_or((794.0, 1123.0));
    Ok((Document::Pdf(Box::new(pdf)), Meta::Deck { slides, width, height }))
}

#[cfg(not(feature = "pdf"))]
fn open_pdf(_: Vec<u8>, _: Option<&str>) -> Result<(Document, Meta), OpenError> {
    Err("PDF の表示には対応していません".into())
}

#[cfg(not(feature = "legacy"))]
fn open_compound(_: &[u8], _: Option<&str>) -> Result<(Document, Meta), OpenError> {
    Err("旧形式とパスワード付きのファイルの表示には対応していません".into())
}

fn open_book(bytes: &[u8], archive: &mut Archive) -> Result<(Document, Meta), String> {
    let fail = |e: xlsx::Error| format!("Excelファイルを開けません: {e}");
    // 保存済みの計算結果をそのまま使い、結果が無い数式があるときだけ計算する。
    let options = xlsx::CalculationOptions { now_serial: Some(now_serial()) };
    let mut book = xlsx::Workbook::open_recalculating_stale(bytes, options, None).map_err(fail)?;
    let parts = Parts::read(archive);
    let names = book.sheet_info().map_err(fail)?.sheet_names;
    let active = book.active_sheet().0 as usize;
    let mut sheets = Vec::new();
    let mut shapes = Vec::new();
    let mut merges = Vec::new();
    let mut unfreeze = Vec::new();
    for (index, name) in names.into_iter().enumerate() {
        let id = xlsx::SheetId(index as u32);
        let info = book.sheet_info_for(id).map_err(fail)?;
        let corner = |row: u32, col: u32| {
            let cell = xlsx::CellRef::new(row.min(xlsx::MAX_ROWS - 1), col.min(xlsx::MAX_COLS - 1));
            book.cell_rect(id, cell).map_or((0.0, 0.0), |r| (r.x, r.y))
        };
        let frozen = corner(info.frozen_rows, info.frozen_cols);
        if info.frozen_rows + info.frozen_cols > 0 {
            unfreeze.push(xlsx::Op::SetFreezePane { sheet: id, pane: None });
        }
        let (hidden, drawing) = parts.sheets.get(index).cloned().unwrap_or_default();
        let drawn = drawing.map_or_else(SheetShapes::default, |part| {
            SheetShapes::load(archive, &part, &|c| {
                let (x, y) = corner(c.row, c.col);
                (f64::from(x) + c.dx, f64::from(y) + c.dy)
            })
        });
        merges.push(
            book.sheet(id)
                .map_err(fail)?
                .merges
                .iter()
                .map(|m| {
                    let (x0, y0) = corner(m.start.row, m.start.col);
                    let (x1, y1) = corner(m.end.row + 1, m.end.col + 1);
                    [x0, y0, x1, y1]
                })
                .collect(),
        );
        let mut notes = Vec::new();
        let unsupported = book.sheet(id).map_err(fail)?.conditional_formats.iter().any(|f| {
            f.rules.iter().any(|r| matches!(r.rule_type.as_str(), "colorScale" | "dataBar" | "iconSet"))
        });
        if unsupported {
            notes.push("条件付き書式のカラースケール・データバー・アイコンは表示されません".into());
        }
        if drawn.is_missing() {
            notes.push("このシートの図形は表示できませんでした".into());
        }
        sheets.push(SheetMeta {
            // 非表示シートは番号を保つため空名で残し、画面側でタブを出さない。
            name: if hidden { String::new() } else { name },
            width: info.content_width.max(drawn.extent.0 as f32 + 40.0),
            height: info.content_height.max(drawn.extent.1 as f32 + 40.0),
            scroll: (info.initial_scroll_x, info.initial_scroll_y),
            frozen,
            notes,
        });
        shapes.push(drawn);
    }
    // 枠の固定は自前で合成する。エンジン任せだと、固定枠をまたぐ結合セル
    // (表題によくある)が枠の位置で切れてしまう。
    if !unfreeze.is_empty() {
        book.apply_ops(unfreeze, options).map_err(fail)?;
    }
    let active = if sheets.get(active).is_some_and(|s| !s.name.is_empty()) {
        active
    } else {
        sheets.iter().position(|s| !s.name.is_empty()).ok_or("表示できるシートがありません")?
    };
    let frozen = sheets.iter().map(|s| s.frozen).collect();
    Ok((
        Document::Book(Box::new(Book { workbook: book, shapes, frozen, merges })),
        Meta::Book { sheets, active },
    ))
}

fn open_deck(bytes: &[u8]) -> Result<(Document, Meta), String> {
    let deck = pptx::Presentation::open(bytes)
        .map_err(|e| format!("PowerPointファイルを開けません: {e}"))?;
    let slides: Vec<_> = deck
        .slides()
        .iter()
        .map(|slide| SlideMeta { hidden: slide.hidden == Some(true) })
        .collect();
    if slides.is_empty() {
        return Err("スライドが1枚もありません".into());
    }
    let model = deck.model();
    // 1インチ=914400EMU=96px
    let (width, height) = (model.width_emu as f32 / 9525.0, model.height_emu as f32 / 9525.0);
    Ok((Document::Deck(Box::new(deck)), Meta::Deck { slides, width, height }))
}

/// 現在時刻(現地)のExcel日付値。
fn now_serial() -> f64 {
    let now = chrono::Local::now().naive_local().and_utc();
    now.timestamp() as f64 / 86_400.0 + 25_569.0
}

pub type Rendered = (Image, Tracks, Vec<String>);

pub fn render(document: &Document, job: Job) -> Result<Rendered, String> {
    match (document, job) {
        (Document::Book(book), Job::Sheet(view)) => render_sheet(book, view),
        (Document::Deck(deck), Job::Slide { index, scale }) => render_slide(deck, index, scale),
        #[cfg(feature = "pdf")]
        (Document::Pdf(pdf), Job::Slide { index, scale }) => {
            let (width, height, rgba, notes) = pdf
                .render(index, scale, MAX_SIDE)
                .ok_or_else(|| format!("{}ページ目を描画できません", index + 1))?;
            Ok((Image { width, height, rgba }, Tracks::default(), notes))
        }
        _ => Err("表示対象が切り替わりました".into()),
    }
}

/// 1方向の表示区間。固定枠があってスクロールしているときだけ2つに分かれる。
struct Span {
    /// 画像内の開始・終了(px)
    from: usize,
    to: usize,
    /// シート上の開始位置(シートpx)
    origin: f32,
}

fn spans(scroll: f32, frozen: f32, total: usize, scale: f32) -> Vec<Span> {
    let edge = ((frozen * scale).round() as usize).min(total);
    if scroll <= 0.0 || edge == 0 {
        return vec![Span { from: 0, to: total, origin: scroll.max(0.0) }];
    }
    let mut out = vec![Span { from: 0, to: edge, origin: 0.0 }];
    if edge < total {
        out.push(Span { from: edge, to: total, origin: edge as f32 / scale + scroll });
    }
    out
}

fn render_sheet(book: &Book, view: SheetView) -> Result<Rendered, String> {
    let fail = |e: xlsx::Error| format!("シートを描画できません: {e}");
    let id = xlsx::SheetId(view.sheet as u32);
    let scale = view.scale;
    let pixels = |v: f32| ((v * scale).round().clamp(1.0, MAX_SIDE)) as usize;
    let (width, height) = (pixels(view.width), pixels(view.height));
    let frozen = book.frozen[view.sheet];
    let columns = spans(view.x, frozen.0, width, scale);
    let rows = spans(view.y, frozen.1, height, scale);
    let mut rgba = vec![255; width * height * 4];
    let mut tracks = Tracks::default();
    let mut notes: Vec<String> = Vec::new();
    let options = xlsx::RenderOptions { scale, ..Default::default() };
    for (r, row) in rows.iter().enumerate() {
        for (c, column) in columns.iter().enumerate() {
            let viewport = xlsx::Viewport {
                x: column.origin,
                y: row.origin,
                width: (column.to - column.from) as f32 / scale,
                height: (row.to - row.from) as f32 / scale,
            };
            let (before, above) = lead(&book.merges[view.sheet], &viewport, scale);
            let before = before.max(spill(&book.workbook, id, &viewport, scale));
            let wide = xlsx::Viewport {
                x: viewport.x - before as f32 / scale,
                y: viewport.y - above as f32 / scale,
                width: viewport.width + before as f32 / scale,
                height: viewport.height + above as f32 / scale,
            };
            let png = book
                .workbook
                .render_png(xlsx::PngTarget::Viewport { sheet: id, viewport: wide }, &options)
                .map_err(fail)?;
            let pane = decode(&png.bytes)?;
            let across = pane.width.saturating_sub(before).min(column.to - column.from) * 4;
            for y in 0..pane.height.saturating_sub(above).min(row.to - row.from) {
                let to = ((row.from + y) * width + column.from) * 4;
                let from = ((above + y) * pane.width + before) * 4;
                rgba[to..to + across].copy_from_slice(&pane.rgba[from..from + across]);
            }
            if let Some(shapes) = book.shapes.get(view.sheet) {
                shapes.paint(
                    &mut rgba,
                    width,
                    (column.from, row.from, column.to, row.to),
                    (f64::from(column.origin), f64::from(row.origin)),
                    scale,
                );
            }
            for note in stand_ins(&png.substitutions) {
                if !notes.contains(&note) {
                    notes.push(note);
                }
            }
            if r > 0 && c > 0 {
                continue;
            }
            let grid = book.workbook.display_list_for(id, &viewport).map_err(fail)?.grid;
            if r == 0 {
                let found = self::tracks(grid.start_col, grid.col_indices.as_deref(), &grid.col_offsets);
                place(&mut tracks.cols, found, column, scale);
            }
            if c == 0 {
                let found = self::tracks(grid.start_row, grid.row_indices.as_deref(), &grid.row_offsets);
                place(&mut tracks.rows, found, row, scale);
            }
        }
    }
    Ok((Image { width, height, rgba }, tracks, notes))
}

/// エンジンは、左上のセルが画面外にある結合セルを描かない。そうした結合セルが
/// 見えているときに、左上まで含めて描くための余分な幅と高さ(px)を求める。
fn lead(merges: &[[f32; 4]], view: &xlsx::Viewport, scale: f32) -> (usize, usize) {
    const BUDGET: f32 = 12_000_000.0;
    let (mut left, mut top) = (view.x, view.y);
    for [x0, y0, x1, y1] in merges {
        let visible = *x0 < view.x + view.width && *x1 > view.x && *y0 < view.y + view.height && *y1 > view.y;
        if !visible {
            continue;
        }
        let (l, t) = (left.min(*x0), top.min(*y0));
        let width = (view.x + view.width - l) * scale;
        let height = (view.y + view.height - t) * scale;
        // 何千行もの結合は、描くと重すぎるので諦める
        if width * height <= BUDGET && width.max(height) <= 16_000.0 {
            (left, top) = (l, t);
        }
    }
    let pixels = |v: f32| (v * scale).round().max(0.0) as usize;
    (pixels(view.x - left), pixels(view.y - top))
}

/// 画面の左外にある長い文章が、空のセルをまたいで画面内まではみ出している場合に、
/// その書き出しまで含めて描くための余分な幅(px)。
fn spill(book: &xlsx::Workbook, id: xlsx::SheetId, view: &xlsx::Viewport, scale: f32) -> usize {
    const REACH: f32 = 2400.0;
    let Ok(sheet) = book.sheet(id) else {
        return 0;
    };
    let at = |row, col| {
        book.cell_rect(id, xlsx::CellRef::new(row, col)).map_or((0.0, 0.0), |r| (r.x, r.y))
    };
    // 行・列の位置は単調に増えるので、二分探索で見えている範囲を求める
    let first = |limit: u32, inside: &dyn Fn(u32) -> bool| {
        let (mut low, mut high) = (0, limit);
        while low < high {
            let middle = low + (high - low) / 2;
            if inside(middle) { high = middle } else { low = middle + 1 }
        }
        low
    };
    let edge = first(xlsx::MAX_COLS - 1, &|col| at(0, col).0 > view.x);
    let top = first(xlsx::MAX_ROWS - 1, &|row| at(row, 0).1 > view.y).saturating_sub(1);
    let bottom = first(xlsx::MAX_ROWS - 1, &|row| at(row, 0).1 >= view.y + view.height);
    let mut left = view.x;
    for row in top..bottom.min(top + 2000) {
        for col in (0..edge).rev() {
            let x = at(row, col).0;
            if view.x - x > REACH {
                break;
            }
            let Some(cell) = sheet.cell(xlsx::CellRef::new(row, col)) else {
                continue;
            };
            match &cell.value {
                xlsx::CellValue::Empty => continue,
                xlsx::CellValue::Text { value: text } => {
                    // 1文字の幅は大きめに見積もる。余分に描いても表示は変わらない
                    if x + text.chars().count() as f32 * 24.0 > view.x {
                        left = left.min(x);
                    }
                }
                _ => {}
            }
            break;
        }
    }
    ((view.x - left) * scale).round().max(0.0) as usize
}

/// 区間の外にはみ出した行・列を切り、画像全体の座標に直して加える。
fn place(out: &mut Vec<(u32, f32, f32)>, found: Vec<(u32, f32, f32)>, span: &Span, scale: f32) {
    let start = span.from as f32 / scale;
    let end = span.to as f32 / scale;
    for (index, offset, size) in found {
        let from = (offset + start).max(start);
        let to = (offset + start + size).min(end);
        if to > from {
            out.push((index, from, to - from));
        }
    }
}

fn tracks(start: u32, indices: Option<&[u32]>, offsets: &[f32]) -> Vec<(u32, f32, f32)> {
    offsets
        .windows(2)
        .enumerate()
        .map(|(i, edge)| {
            let index = indices.and_then(|all| all.get(i).copied()).unwrap_or(start + i as u32);
            (index, edge[0], edge[1] - edge[0])
        })
        .collect()
}

fn render_slide(deck: &pptx::Presentation, index: usize, scale: f32) -> Result<Rendered, String> {
    let model = deck.model();
    let side = model.width_emu.max(model.height_emu) as f32 / 9525.0;
    let options =
        pptx::RenderOptions { scale: scale.min(MAX_SIDE / side), ..Default::default() };
    let png = deck
        .render_png(pptx::PngTarget { slide: index }, &options)
        .map_err(|e| format!("スライド{}を描画できません: {e}", index + 1))?;
    let mut notes = stand_ins(&png.substitutions);
    if png.unavailable_images > 0 {
        notes.push(format!("表示できない画像が{}個あります", png.unavailable_images));
    }
    Ok((decode(&png.bytes)?, Tracks::default(), notes))
}

fn stand_ins(list: &[pptx::fonts::FontSubstitution]) -> Vec<String> {
    list.iter()
        .map(|s| format!("フォント「{}」が無いため「{}」で表示", s.requested, s.used))
        .collect()
}

pub(crate) fn decode(bytes: &[u8]) -> Result<Image, String> {
    let fail = |e: png::DecodingError| format!("描画結果を読めません: {e}");
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().map_err(fail)?;
    let mut rgba = vec![0; reader.output_buffer_size().ok_or("画像が大きすぎます")?];
    let info = reader.next_frame(&mut rgba).map_err(fail)?;
    if info.color_type != png::ColorType::Rgba {
        return Err("描画結果の形式が想定外です".into());
    }
    Ok(Image { width: info.width as usize, height: info.height as usize, rgba })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// 閉じたあとに開いた資料の結果だけが、いまの資料のものとして届く。
    #[test]
    fn close_makes_earlier_results_stale() {
        let mut engine = Engine::start(|| {});
        let next = |engine: &Engine| engine.events.recv_timeout(Duration::from_secs(60)).unwrap();
        engine.open("missing-1.xlsx".into());
        let (first, event) = next(&engine);
        assert!(engine.is_current(first) && matches!(event, Event::OpenFailed { .. }));
        engine.close();
        assert!(!engine.is_current(first));
        engine.open("missing-2.xlsx".into());
        let (second, event) = next(&engine);
        assert!(engine.is_current(second));
        assert!(matches!(event, Event::OpenFailed { path, .. } if path == Path::new("missing-2.xlsx")));
    }
}
