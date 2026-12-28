// 配布版ではコンソール窓を出さない
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::HashMap;
use std::path::PathBuf;

use eframe::egui::{
    self, Align2, Color32, ColorImage, CornerRadius, FontId, Key, Modifiers, Pos2, Rect, Sense,
    Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2,
};
use office_render::engine::{Engine, Event, Image, Job, Meta, SheetMeta, SheetView, SlideMeta, Tracks};

const PAPER: Color32 = Color32::WHITE;
const DESK: Color32 = Color32::from_rgb(0xE9, 0xEB, 0xEE);
const BAR: Color32 = Color32::from_rgb(0xF6, 0xF7, 0xF8);
const RULE: Color32 = Color32::from_rgb(0xD0, 0xD4, 0xD9);
const INK: Color32 = Color32::from_rgb(0x1F, 0x24, 0x2A);
const FAINT: Color32 = Color32::from_rgb(0x5B, 0x64, 0x6E);
const ACCENT: Color32 = Color32::from_rgb(0x1B, 0x6E, 0x53);
const WARN: Color32 = Color32::from_rgb(0x9A, 0x4B, 0x00);

const HEADER_W: f32 = 52.0;
const HEADER_H: f32 = 22.0;
const SCROLLBAR: f32 = 14.0;
const THUMB_W: f32 = 168.0;
/// 手元に残しておく大きなスライド画像の数
const KEEP_SLIDES: usize = 8;

/// 窓のアイコン(64px, RGBA)。build.rs が描く。
const WINDOW_ICON: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/icon.rgba"));

/// 窓のタイトル。資料を開いているときは「ファイル名 - reOfficePeak」。
const APP_TITLE: &str = "reOfficePeak";
/// 待ち受け(ファイルを開く前)の小さな窓。
const COMPACT_SIZE: Vec2 = vec2(280.0, 140.0);
/// 資料を表示するときの窓。
const FULL_SIZE: Vec2 = vec2(1280.0, 820.0);
const MIN_SIZE: Vec2 = vec2(280.0, 140.0);

#[cfg(windows)]
mod tray;

fn main() -> eframe::Result {
    let first = std::env::args_os().nth(1);
    // タスクトレイに常駐する(オン・オフ式。この引数で起動したときだけ)
    if first.as_deref() == Some(std::ffi::OsStr::new("--tray")) {
        #[cfg(windows)]
        {
            tray::run();
            return Ok(());
        }
    }
    // exeのアイコンに落とした場合や「プログラムから開く」。2つ目以降の引数は無視する
    let path = first.filter(|a| a != "--tray").map(PathBuf::from);
    let icon = egui::IconData { rgba: WINDOW_ICON.to_vec(), width: 64, height: 64 };
    let size = if path.is_some() { FULL_SIZE } else { COMPACT_SIZE };
    let options = || eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(APP_TITLE)
            .with_icon(icon.clone())
            .with_inner_size(size)
            .with_min_inner_size(MIN_SIZE)
            .with_drag_and_drop(true),
        ..Default::default()
    };
    // Windowsでは DirectX 12 を使う(GPUの無いVMやリモートデスクトップでも、
    // OS付属のソフトウェア描画で動く)。だめなら OpenGL で開き直す。
    #[cfg(windows)]
    {
        let mut first = options();
        first.renderer = eframe::Renderer::Wgpu;
        let path = path.clone();
        let app = Box::new(move |cc: &eframe::CreationContext<'_>| -> Result<Box<dyn eframe::App>, _> {
            Ok(Box::new(App::with_file(cc, path)))
        });
        if eframe::run_native(APP_TITLE, first, app).is_ok() {
            return Ok(());
        }
    }
    let mut last = options();
    last.renderer = eframe::Renderer::Glow;
    eframe::run_native(APP_TITLE, last, Box::new(move |cc| Ok(Box::new(App::with_file(cc, path)))))
}

struct SheetImage {
    texture: TextureHandle,
    view: SheetView,
    tracks: Tracks,
    size: Vec2,
}

struct Book {
    sheets: Vec<SheetMeta>,
    active: usize,
    /// シートごとの位置を覚えておく
    scroll: Vec<Vec2>,
    zoom: f32,
    image: Option<SheetImage>,
    asked: Option<SheetView>,
}

struct SlideImage {
    texture: TextureHandle,
    scale: f32,
}

struct Deck {
    slides: Vec<SlideMeta>,
    size: Vec2,
    /// `size` と縦横比が違うページ(PDFの横向きのページなど)。描いた結果から知る
    odd_sizes: HashMap<usize, Vec2>,
    index: usize,
    /// None は「画面に合わせる」
    zoom: Option<f32>,
    pan: Vec2,
    large: HashMap<usize, SlideImage>,
    thumbs: HashMap<usize, TextureHandle>,
    asked: Option<(usize, f32)>,
    thumbs_asked: f32,
    reveal: bool,
    full: bool,
    wheel: f32,
}

/// パスワードの入力待ち。
struct Locked {
    path: PathBuf,
    /// 「パスワードがかかっています」「パスワードが違います」
    reason: String,
    password: String,
    focused: bool,
}

enum View {
    Empty,
    Loading,
    Failed(String),
    Locked(Locked),
    Book(Book),
    Deck(Deck),
}

struct App {
    engine: Engine,
    view: View,
    title: String,
    notes: Vec<String>,
    error: Option<String>,
    /// 待ち受けの小さな窓のまま。資料を開いたら広げる
    compact: bool,
}

fn install_fonts(ctx: &egui::Context) {
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    let candidates = [
        (format!(r"{windir}\Fonts\YuGothM.ttc"), 1), // Yu Gothic UI
        (format!(r"{windir}\Fonts\meiryo.ttc"), 2),  // Meiryo UI
        (format!(r"{windir}\Fonts\msgothic.ttc"), 1), // MS UI Gothic
        ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc".into(), 0),
    ];
    let mut fonts = egui::FontDefinitions::default();
    for (path, index) in candidates {
        if let Ok(bytes) = std::fs::read(&path) {
            let mut data = egui::FontData::from_owned(bytes);
            data.index = index;
            fonts.font_data.insert("ui".into(), data.into());
            for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                fonts.families.entry(family).or_default().insert(0, "ui".into());
            }
            break;
        }
    }
    ctx.set_fonts(fonts);
}

impl App {
    /// `path` があれば直接開く(大きな窓)。無ければ小さな待ち受けの窓。
    fn with_file(cc: &eframe::CreationContext<'_>, path: Option<PathBuf>) -> Self {
        install_fonts(&cc.egui_ctx);
        cc.egui_ctx.set_theme(egui::Theme::Light);
        // Ctrl+ホイールは資料の拡大に使うので、画面部品の拡大は止める
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let ctx = cc.egui_ctx.clone();
        let mut app = Self {
            engine: Engine::start(move || ctx.request_repaint()),
            view: View::Empty,
            title: String::new(),
            notes: Vec::new(),
            error: None,
            compact: path.is_none(),
        };
        if let Some(path) = path {
            app.open(path);
        }
        app
    }

    fn open(&mut self, path: PathBuf) {
        self.notes.clear();
        self.error = None;
        self.title = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.view = View::Loading;
        self.engine.open(path);
    }

    fn receive(&mut self, ctx: &egui::Context) {
        while let Ok((generation, event)) = self.engine.events.try_recv() {
            if !self.engine.is_current(generation) {
                continue;
            }
            if self.compact && matches!(event, Event::Opened { .. }) {
                self.compact = false;
                grow(ctx);
            }
            match event {
                Event::Opened { meta: Meta::Book { sheets, active }, .. } => {
                    self.view = View::Book(Book {
                        scroll: sheets.iter().map(|s| vec2(s.scroll.0, s.scroll.1)).collect(),
                        sheets,
                        active,
                        zoom: 1.0,
                        image: None,
                        asked: None,
                    });
                }
                Event::Opened { meta: Meta::Deck { slides, width, height }, .. } => {
                    self.view = View::Deck(Deck {
                        slides,
                        size: vec2(width, height),
                        odd_sizes: HashMap::new(),
                        index: 0,
                        zoom: None,
                        pan: Vec2::ZERO,
                        large: HashMap::new(),
                        thumbs: HashMap::new(),
                        asked: None,
                        thumbs_asked: 0.0,
                        reveal: true,
                        full: false,
                        wheel: 0.0,
                    });
                }
                Event::OpenFailed { path, message, needs_password: true } => {
                    self.view = View::Locked(Locked { path, reason: message, password: String::new(), focused: false });
                }
                Event::OpenFailed { message, .. } => self.view = View::Failed(message),
                Event::RenderFailed { message, .. } => self.error = Some(message),
                Event::Rendered { job, image, tracks, notes } => {
                    self.error = None;
                    for note in notes {
                        if !self.notes.contains(&note) {
                            self.notes.push(note);
                        }
                    }
                    match (&mut self.view, job) {
                        (View::Book(book), Job::Sheet(view)) => {
                            book.image = Some(SheetImage {
                                size: vec2(image.width as f32, image.height as f32),
                                texture: upload(ctx, "sheet", image, TextureOptions::NEAREST),
                                view,
                                tracks,
                            });
                        }
                        (View::Deck(deck), Job::Slide { index, scale }) => {
                            learn_size(deck, index, &image, scale);
                            if (scale - deck.thumbs_asked).abs() < 1e-4 {
                                let texture = upload(ctx, "thumb", image, TextureOptions::LINEAR);
                                deck.thumbs.insert(index, texture);
                            } else {
                                let texture = upload(ctx, "slide", image, TextureOptions::LINEAR);
                                deck.large.insert(index, SlideImage { texture, scale });
                                let current = deck.index;
                                while deck.large.len() > KEEP_SLIDES {
                                    let far = deck.large.keys().copied().max_by_key(|i| i.abs_diff(current));
                                    deck.large.remove(&far.unwrap_or(index));
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }
}

/// 待ち受けの小さな窓を、資料を表示する大きさに広げる。左上の位置はそのまま。
/// 画面より大きくならないようにする(画面の9割まで)。
fn grow(ctx: &egui::Context) {
    let monitor = ctx.input(|i| i.viewport().monitor_size);
    let size = monitor.map_or(FULL_SIZE, |m| FULL_SIZE.min(m * 0.9)).max(MIN_SIZE);
    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
}

fn upload(ctx: &egui::Context, name: &str, image: Image, options: TextureOptions) -> TextureHandle {
    let pixels = ColorImage::from_rgba_unmultiplied([image.width, image.height], &image.rgba);
    ctx.load_texture(name, pixels, options)
}

fn whole() -> Rect {
    Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0))
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.receive(&ctx);
        let dropped = ctx.input(|i| i.raw.dropped_files.iter().next().map(|f| f.path().to_path_buf()));
        if let Some(path) = dropped {
            self.open(path);
        }
        let title = if self.title.is_empty() {
            APP_TITLE.to_owned()
        } else {
            format!("{} - {APP_TITLE}", self.title)
        };
        if ctx.input(|i| i.viewport().title.as_deref() != Some(&title)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        }

        let screen = ui.max_rect();
        ui.painter().rect_filled(screen, 0.0, DESK);
        let mut unlock = None;
        match &mut self.view {
            View::Empty => message(ui, screen, "D&D", ""),
            View::Loading => {
                message(ui, screen, "読み込んでいます…", &self.title);
            }
            View::Failed(reason) => message(ui, screen, "開けませんでした", reason),
            View::Locked(locked) => {
                if let Some(password) = password_form(ui, screen, locked) {
                    unlock = Some((locked.path.clone(), password));
                }
            }
            View::Book(book) => {
                let (body, bar) = split_bottom(screen, 34.0);
                book_body(ui, body, book, &self.engine);
                book_bar(ui, bar, book, &self.notes, self.error.as_deref());
            }
            View::Deck(deck) => {
                deck_keys(&ctx, deck);
                if deck.full {
                    ui.painter().rect_filled(screen, 0.0, Color32::BLACK);
                    slide_area(ui, screen, deck, &self.engine);
                } else {
                    let (body, bar) = split_bottom(screen, 34.0);
                    let edge = body.left() + THUMB_W + 56.0;
                    let strip = Rect::from_min_max(body.min, pos2(edge, body.bottom()));
                    let main = Rect::from_min_max(pos2(edge, body.top()), body.max);
                    slide_area(ui, main, deck, &self.engine);
                    thumbnails(ui, strip, deck, &self.engine);
                    deck_bar(ui, bar, deck, &self.notes, self.error.as_deref());
                }
            }
        }
        if let Some((path, password)) = unlock {
            self.view = View::Loading;
            self.engine.open_with_password(path, password);
        }
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("drop")));
            let small = is_small(screen);
            painter.rect_filled(screen, 0.0, Color32::from_white_alpha(215));
            painter.rect_stroke(
                screen.shrink(if small { 6.0 } else { 14.0 }),
                CornerRadius::same(if small { 6 } else { 10 }),
                Stroke::new(3.0, ACCENT),
                StrokeKind::Inside,
            );
            let size = if small { 18.0 } else { 26.0 };
            painter.text(screen.center(), Align2::CENTER_CENTER, "ドロップして開く", FontId::proportional(size), ACCENT);
        }
    }
}

fn split_bottom(rect: Rect, height: f32) -> (Rect, Rect) {
    let edge = rect.bottom() - height;
    (
        Rect::from_min_max(rect.min, pos2(rect.right(), edge)),
        Rect::from_min_max(pos2(rect.left(), edge), rect.max),
    )
}

/// 待ち受けの小さな窓くらいの大きさか。文字を小さくして収める。
fn is_small(rect: Rect) -> bool {
    rect.width() < 360.0
}

/// 中央に見出しと説明を出す。説明が空なら見出しだけを真ん中に置く。
fn message(ui: &mut Ui, rect: Rect, head: &str, detail: &str) {
    let painter = ui.painter();
    let center = rect.center();
    let small = is_small(rect);
    let (head_size, detail_size, gap) = if small { (18.0, 12.0, 12.0) } else { (26.0, 15.0, 18.0) };
    if detail.is_empty() {
        painter.text(center, Align2::CENTER_CENTER, head, FontId::proportional(head_size), INK);
        return;
    }
    painter.text(center - vec2(0.0, gap), Align2::CENTER_CENTER, head, FontId::proportional(head_size), INK);
    let width = if small { (rect.width() - 24.0).max(60.0) } else { (rect.width() - 80.0).max(100.0) };
    let galley = painter.layout(detail.to_owned(), FontId::proportional(detail_size), FAINT, width);
    painter.galley(center + vec2(-galley.size().x / 2.0, gap * 0.6), galley, FAINT);
}

/// パスワードの入力欄。Enter か「開く」で、入力されたパスワードを返す。
/// 待ち受けの小さな窓(280x140)にも収まる大きさにする。
fn password_form(ui: &mut Ui, rect: Rect, locked: &mut Locked) -> Option<String> {
    let small = is_small(rect);
    let (head_size, field_width) = if small { (14.0, 160.0) } else { (20.0, 240.0) };
    let row = vec2(field_width + 62.0, 28.0);
    let head = rect.center() - vec2(0.0, if small { 22.0 } else { 34.0 });
    ui.painter().text(head, Align2::CENTER_CENTER, &locked.reason, FontId::proportional(head_size), INK);
    let area = Rect::from_center_size(rect.center() + vec2(0.0, if small { 12.0 } else { 14.0 }), row);
    let mut submit = false;
    ui.scope_builder(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
        let field = ui.add(
            egui::TextEdit::singleline(&mut locked.password)
                .password(true)
                .hint_text("パスワード")
                .desired_width(field_width),
        );
        if !locked.focused {
            field.request_focus();
            locked.focused = true;
        }
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let clicked = ui.button("開く").clicked();
        submit = (entered || clicked) && !locked.password.is_empty();
        if entered && !submit {
            field.request_focus();
        }
    });
    // 入力したパスワードは手元に残さない
    submit.then(|| std::mem::take(&mut locked.password))
}

/// 下端のバー。右側の部品を先に置き、残りを `left` に渡す。
fn bottom_bar(
    ui: &mut Ui,
    rect: Rect,
    notes: &[String],
    error: Option<&str>,
    right: impl FnOnce(&mut Ui),
    left: impl FnOnce(&mut Ui),
) {
    ui.painter().rect_filled(rect, 0.0, BAR);
    ui.painter().hline(rect.x_range(), rect.top(), Stroke::new(1.0, RULE));
    let inner = rect.shrink2(vec2(10.0, 4.0));
    let mut bar = ui.new_child(
        egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    right(&mut bar);
    if !notes.is_empty() {
        bar.separator();
        bar.menu_button(
            egui::RichText::new(format!("表示の注意 {}件", notes.len())).color(WARN),
            |ui| {
                ui.set_max_width(460.0);
                for note in notes {
                    ui.label(note);
                }
            },
        );
    }
    if let Some(error) = error {
        bar.label(egui::RichText::new(error).color(Color32::from_rgb(0xB0, 0x1E, 0x1E)));
    }
    bar.with_layout(egui::Layout::left_to_right(egui::Align::Center), left);
}

// ---------------------------------------------------------------- Excel

fn column_name(mut index: u32) -> String {
    let mut name = Vec::new();
    loop {
        name.push(b'A' + (index % 26) as u8);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    name.reverse();
    String::from_utf8(name).unwrap_or_default()
}

fn zoom_step(zoom: f32, up: bool) -> f32 {
    const STEPS: [f32; 11] = [0.25, 0.4, 0.5, 0.65, 0.8, 0.9, 1.0, 1.25, 1.5, 2.0, 3.0];
    if up {
        STEPS.into_iter().find(|s| *s > zoom + 0.01).unwrap_or(3.0)
    } else {
        STEPS.into_iter().rev().find(|s| *s < zoom - 0.01).unwrap_or(0.25)
    }
}

fn switch_sheet(book: &mut Book, forward: bool) {
    let count = book.sheets.len();
    let mut next = book.active;
    loop {
        if forward && next + 1 < count {
            next += 1;
        } else if !forward && next > 0 {
            next -= 1;
        } else {
            return;
        }
        if !book.sheets[next].name.is_empty() {
            book.active = next;
            return;
        }
    }
}

fn book_body(ui: &mut Ui, rect: Rect, book: &mut Book, engine: &Engine) {
    let ctx = ui.ctx().clone();
    let ppp = ctx.pixels_per_point();
    let snap = |v: f32| (v * ppp).round() / ppp;
    let grid = Rect::from_min_max(
        pos2(snap(rect.left() + HEADER_W), snap(rect.top() + HEADER_H)),
        pos2(snap(rect.right() - SCROLLBAR), snap(rect.bottom() - SCROLLBAR)),
    );
    if grid.width() < 20.0 || grid.height() < 20.0 {
        return;
    }
    let response = ui.interact(grid, ui.scope_id().with("grid"), Sense::click_and_drag());

    let (wheel, pinch) = ctx.input(|i| (i.smooth_scroll_delta(), i.zoom_delta().powf(0.4)));
    if response.hovered() && pinch != 1.0 {
        // カーソル位置のセルが動かないように拡大する
        let at = response.hover_pos().unwrap_or(grid.min) - grid.min;
        let zoom = (book.zoom * pinch).clamp(0.25, 3.0);
        book.scroll[book.active] += at / book.zoom - at / zoom;
        book.zoom = zoom;
    }
    keys_for_book(&ctx, book, grid.size());
    let sheet = &book.sheets[book.active];
    let visible = grid.size() / book.zoom;
    let limit = vec2((sheet.width - visible.x).max(0.0), (sheet.height - visible.y).max(0.0));
    let scroll = &mut book.scroll[book.active];
    if response.hovered() {
        *scroll -= wheel / book.zoom;
    }
    if response.dragged() {
        *scroll -= response.drag_delta() / book.zoom;
    }
    let along = Rect::from_min_max(pos2(grid.left(), grid.bottom()), pos2(grid.right(), rect.bottom()));
    let down = Rect::from_min_max(pos2(grid.right(), grid.top()), pos2(rect.right(), grid.bottom()));
    scrollbar(ui, along, true, &mut scroll.x, limit.x, visible.x);
    scrollbar(ui, down, false, &mut scroll.y, limit.y, visible.y);
    *scroll = scroll.clamp(Vec2::ZERO, limit);

    let want = SheetView {
        sheet: book.active,
        x: scroll.x,
        y: scroll.y,
        width: visible.x,
        height: visible.y,
        scale: book.zoom * ppp,
    };
    if book.asked != Some(want) {
        book.asked = Some(want);
        engine.render(Job::Sheet(want));
    }

    ui.painter().rect_filled(grid, 0.0, PAPER);
    let painter = ui.painter_at(rect);
    painter.rect_filled(Rect::from_min_max(rect.min, pos2(rect.right(), grid.top())), 0.0, BAR);
    painter.rect_filled(Rect::from_min_max(rect.min, pos2(grid.left(), rect.bottom())), 0.0, BAR);
    if let Some(image) = book.image.as_ref().filter(|i| i.view.sheet == book.active) {
        // 新しい描画が届くまでは、手元の画像をずらして(伸ばして)つなぐ。
        let factor = want.scale / image.view.scale;
        let frozen = sheet.frozen;
        let shift = |now: f32, then: f32, frozen: f32| {
            if frozen > 0.0 { 0.0 } else { snap((then - now) * book.zoom) }
        };
        let offset = vec2(shift(want.x, image.view.x, frozen.0), shift(want.y, image.view.y, frozen.1));
        let area = Rect::from_min_size(grid.min + offset, image.size / ppp * factor);
        ui.painter_at(grid).image(image.texture.id(), area, whole(), Color32::WHITE);

        let columns = ui.painter_at(Rect::from_min_max(pos2(grid.left(), rect.top()), pos2(grid.right(), grid.top())));
        let font = FontId::proportional(12.0);
        for (index, at, size) in &image.tracks.cols {
            let x = grid.left() + offset.x + (at + size) * book.zoom;
            columns.vline(snap(x), rect.top()..=grid.top(), Stroke::new(1.0, RULE));
            if size * book.zoom > 12.0 {
                let center = pos2(x - size * book.zoom / 2.0, (rect.top() + grid.top()) / 2.0);
                columns.text(center, Align2::CENTER_CENTER, column_name(*index), font.clone(), FAINT);
            }
        }
        let rows = ui.painter_at(Rect::from_min_max(pos2(rect.left(), grid.top()), pos2(grid.left(), grid.bottom())));
        for (index, at, size) in &image.tracks.rows {
            let y = grid.top() + offset.y + (at + size) * book.zoom;
            rows.hline(rect.left()..=grid.left(), snap(y), Stroke::new(1.0, RULE));
            if size * book.zoom > 9.0 {
                let center = pos2((rect.left() + grid.left()) / 2.0, y - size * book.zoom / 2.0);
                rows.text(center, Align2::CENTER_CENTER, (index + 1).to_string(), font.clone(), FAINT);
            }
        }
        // ウィンドウ枠の固定線
        let line = Stroke::new(1.0, Color32::from_rgb(0x7A, 0x83, 0x8C));
        let cross = grid.min + vec2(frozen.0, frozen.1) * book.zoom;
        if frozen.0 > 0.0 && cross.x < grid.right() {
            painter.vline(snap(cross.x), grid.y_range(), line);
        }
        if frozen.1 > 0.0 && cross.y < grid.bottom() {
            painter.hline(grid.x_range(), snap(cross.y), line);
        }
    }
    painter.hline(rect.x_range(), grid.top(), Stroke::new(1.0, RULE));
    painter.vline(grid.left(), rect.y_range(), Stroke::new(1.0, RULE));
}

fn keys_for_book(ctx: &egui::Context, book: &mut Book, size: Vec2) {
    let page = size * 0.9 / book.zoom;
    ctx.input_mut(|i| {
        if i.consume_key(Modifiers::COMMAND, Key::PageDown) {
            switch_sheet(book, true);
        }
        if i.consume_key(Modifiers::COMMAND, Key::PageUp) {
            switch_sheet(book, false);
        }
        if i.consume_key(Modifiers::COMMAND, Key::Home) {
            book.scroll[book.active] = Vec2::ZERO;
        }
        if i.consume_key(Modifiers::COMMAND, Key::End) {
            // 範囲の右下。行き過ぎた分は呼び出し側で収まる
            let sheet = &book.sheets[book.active];
            book.scroll[book.active] = vec2(sheet.width, sheet.height);
        }
        if i.consume_key(Modifiers::COMMAND, Key::Num0) {
            book.zoom = 1.0;
        }
        for (key, by) in [
            (Key::ArrowUp, vec2(0.0, -40.0)),
            (Key::ArrowDown, vec2(0.0, 40.0)),
            (Key::ArrowLeft, vec2(-80.0, 0.0)),
            (Key::ArrowRight, vec2(80.0, 0.0)),
            (Key::PageUp, vec2(0.0, -page.y)),
            (Key::PageDown, vec2(0.0, page.y)),
        ] {
            let times = i.count_and_consume_key(Modifiers::NONE, key);
            book.scroll[book.active] += by * times as f32;
        }
        if i.consume_key(Modifiers::NONE, Key::Home) {
            book.scroll[book.active].x = 0.0;
        }
    });
}

fn scrollbar(ui: &mut Ui, rect: Rect, across: bool, value: &mut f32, limit: f32, visible: f32) {
    let response = ui.interact(rect, ui.scope_id().with(("scrollbar", across)), Sense::click_and_drag());
    ui.painter().rect_filled(rect, 0.0, BAR);
    if limit <= 0.0 {
        return;
    }
    let length = if across { rect.width() } else { rect.height() };
    let handle = (length * visible / (visible + limit)).max(28.0).min(length);
    let travel = (length - handle).max(1.0);
    if let Some(pointer) = response.interact_pointer_pos() {
        let at = if across { pointer.x - rect.left() } else { pointer.y - rect.top() };
        let start = travel * (*value / limit).clamp(0.0, 1.0);
        let inside = at >= start && at <= start + handle;
        if response.dragged() && !response.drag_started() || inside {
            let delta = if across { response.drag_delta().x } else { response.drag_delta().y };
            *value += delta / travel * limit;
        } else if response.drag_started() || response.clicked() {
            *value = (at - handle / 2.0) / travel * limit;
        }
    }
    *value = value.clamp(0.0, limit);
    let start = travel * (*value / limit);
    let thumb = if across {
        Rect::from_min_size(rect.min + vec2(start, 3.0), vec2(handle, rect.height() - 6.0))
    } else {
        Rect::from_min_size(rect.min + vec2(3.0, start), vec2(rect.width() - 6.0, handle))
    };
    let color = if response.dragged() || response.hovered() { FAINT } else { Color32::from_rgb(0xAE, 0xB5, 0xBD) };
    ui.painter().rect_filled(thumb, CornerRadius::same(4), color);
}

fn book_bar(ui: &mut Ui, rect: Rect, book: &mut Book, notes: &[String], error: Option<&str>) {
    let mut all = book.sheets[book.active].notes.clone();
    all.extend_from_slice(notes);
    let mut zoom = book.zoom;
    let mut active = book.active;
    bottom_bar(
        ui,
        rect,
        &all,
        error,
        |ui| {
            if ui.button("＋").clicked() {
                zoom = zoom_step(zoom, true);
            }
            if ui.button(format!("{:.0}%", zoom * 100.0)).on_hover_text("100%に戻す").clicked() {
                zoom = 1.0;
            }
            if ui.button("－").clicked() {
                zoom = zoom_step(zoom, false);
            }
        },
        |ui| {
            egui::ScrollArea::horizontal()
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    for (index, sheet) in book.sheets.iter().enumerate() {
                        if sheet.name.is_empty() {
                            continue;
                        }
                        let selected = index == active;
                        let text = egui::RichText::new(&sheet.name).color(if selected { ACCENT } else { INK });
                        let tab = ui.selectable_label(selected, text);
                        if tab.clicked() {
                            active = index;
                        }
                    }
                });
        },
    );
    book.zoom = zoom;
    book.active = active;
}

// ----------------------------------------------------------- PowerPoint

fn go(deck: &mut Deck, to: usize) {
    let to = to.min(deck.slides.len() - 1);
    if to != deck.index {
        deck.index = to;
        deck.pan = Vec2::ZERO;
        deck.reveal = true;
    }
}

fn deck_keys(ctx: &egui::Context, deck: &mut Deck) {
    let (next, back, first, last, toggle, leave, fit) = ctx.input(|i| {
        let any = |keys: &[Key]| keys.iter().any(|k| i.key_pressed(*k));
        (
            any(&[Key::ArrowRight, Key::ArrowDown, Key::PageDown, Key::Space, Key::Enter]),
            any(&[Key::ArrowLeft, Key::ArrowUp, Key::PageUp, Key::Backspace]),
            any(&[Key::Home]),
            any(&[Key::End]),
            any(&[Key::F5, Key::F11]),
            any(&[Key::Escape]),
            i.modifiers.command && i.key_pressed(Key::Num0),
        )
    });
    if next {
        go(deck, deck.index + 1);
    }
    if back {
        go(deck, deck.index.saturating_sub(1));
    }
    if first {
        go(deck, 0);
    }
    if last {
        go(deck, usize::MAX);
    }
    if fit {
        deck.zoom = None;
        deck.pan = Vec2::ZERO;
    }
    if toggle || (leave && deck.full) {
        deck.full = !deck.full && toggle;
        deck.zoom = None;
        deck.pan = Vec2::ZERO;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(deck.full));
    }
}

/// そのページの大きさ。ほとんどは資料全体の `size` と同じ。
fn page_size(deck: &Deck, index: usize) -> Vec2 {
    deck.odd_sizes.get(&index).copied().unwrap_or(deck.size)
}

/// 描いた画像から、縦横比が違うページの大きさを覚える。一度覚えたら変えない
/// (変えると「画面に合わせる」倍率が揺れて、描き直しが続くため)。
fn learn_size(deck: &mut Deck, index: usize, image: &Image, scale: f32) {
    if deck.odd_sizes.contains_key(&index) || image.width == 0 || image.height == 0 {
        return;
    }
    let ratio = image.height as f32 / image.width as f32;
    let usual = deck.size.y / deck.size.x;
    if (ratio / usual - 1.0).abs() > 0.02 {
        // 大きすぎて縮めて描かれた場合でも、縦横比だけは正しい
        let width = (image.width as f32 / scale).max(1.0);
        deck.odd_sizes.insert(index, vec2(width, width * ratio));
    }
}

fn slide_area(ui: &mut Ui, rect: Rect, deck: &mut Deck, engine: &Engine) {
    let ctx = ui.ctx().clone();
    let ppp = ctx.pixels_per_point();
    let response = ui.interact(rect, ui.scope_id().with("slide"), Sense::click_and_drag());
    let room = if deck.full { rect } else { rect.shrink(18.0) };
    let page = page_size(deck, deck.index);
    let fit = (room.width() / page.x).min(room.height() / page.y).max(0.05);
    let (wheel, pinch) = ctx.input(|i| (i.smooth_scroll_delta(), i.zoom_delta().powf(0.4)));
    if response.hovered() && pinch != 1.0 {
        let old = deck.zoom.unwrap_or(fit);
        let new = (old * pinch).clamp(0.1, 4.0);
        let at = response.hover_pos().unwrap_or(rect.center()) - rect.center();
        deck.pan = at - (at - deck.pan) * (new / old);
        deck.zoom = Some(new);
    }
    let zoom = deck.zoom.unwrap_or(fit);
    let size = page * zoom;
    let slack = vec2((size.x - room.width()).max(0.0), (size.y - room.height()).max(0.0)) / 2.0;
    if response.hovered() {
        if slack.y > 0.0 {
            deck.pan += wheel;
        } else {
            // 画面に収まっているときは、ホイールでページ送り
            deck.wheel += wheel.y;
            if deck.wheel <= -40.0 {
                go(deck, deck.index + 1);
                deck.wheel = 0.0;
            } else if deck.wheel >= 40.0 {
                go(deck, deck.index.saturating_sub(1));
                deck.wheel = 0.0;
            }
            if wheel.y == 0.0 {
                deck.wheel = 0.0;
            }
        }
    }
    deck.pan += response.drag_delta();
    deck.pan = deck.pan.clamp(-slack, slack);
    if deck.full && response.clicked() {
        go(deck, deck.index + 1);
    }

    let scale = zoom * ppp;
    if deck.asked != Some((deck.index, scale)) {
        deck.asked = Some((deck.index, scale));
        let ready = |deck: &Deck, i: usize| deck.large.get(&i).is_some_and(|s| s.scale == scale);
        if !ready(deck, deck.index) {
            engine.render(Job::Slide { index: deck.index, scale });
        }
        if deck.zoom.is_none() && deck.index + 1 < deck.slides.len() && !ready(deck, deck.index + 1) {
            engine.render_idle(Job::Slide { index: deck.index + 1, scale });
        }
    }

    let min = rect.center() + deck.pan - size / 2.0;
    let min = pos2((min.x * ppp).round() / ppp, (min.y * ppp).round() / ppp);
    let area = Rect::from_min_size(min, size);
    let painter = ui.painter_at(rect);
    if !deck.full {
        painter.rect_filled(area.translate(vec2(0.0, 2.0)).expand(1.0), 0.0, Color32::from_black_alpha(36));
    }
    painter.rect_filled(area, 0.0, PAPER);
    let texture = deck.large.get(&deck.index).map(|s| &s.texture).or_else(|| deck.thumbs.get(&deck.index));
    if let Some(texture) = texture {
        painter.image(texture.id(), area, whole(), Color32::WHITE);
    }
}

fn thumbnails(ui: &mut Ui, rect: Rect, deck: &mut Deck, engine: &Engine) {
    ui.painter().rect_filled(rect, 0.0, BAR);
    ui.painter().vline(rect.right(), rect.y_range(), Stroke::new(1.0, RULE));
    let scale = THUMB_W / deck.size.x * ui.ctx().pixels_per_point();
    if (scale - deck.thumbs_asked).abs() > 1e-4 {
        deck.thumbs_asked = scale;
        for index in 0..deck.slides.len() {
            engine.render_idle(Job::Slide { index, scale });
        }
    }
    let mut chosen = None;
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(vec2(6.0, 6.0))));
    egui::ScrollArea::vertical().auto_shrink(false).show(&mut child, |ui| {
        ui.spacing_mut().item_spacing.y = 10.0;
        for (index, slide) in deck.slides.iter().enumerate() {
            let page = page_size(deck, index);
            let height = THUMB_W * page.y / page.x;
            let (cell, response) =
                ui.allocate_exact_size(vec2(THUMB_W + 34.0, height + 4.0), Sense::click());
            let selected = index == deck.index;
            if selected && deck.reveal {
                response.scroll_to_me(None);
            }
            if !ui.is_rect_visible(cell) {
                continue;
            }
            let area = Rect::from_min_size(cell.min + vec2(30.0, 2.0), vec2(THUMB_W, height));
            let painter = ui.painter();
            let color = if selected { ACCENT } else { FAINT };
            painter.text(cell.min + vec2(24.0, 2.0), Align2::RIGHT_TOP, (index + 1).to_string(), FontId::proportional(12.0), color);
            painter.rect_filled(area, 0.0, PAPER);
            if let Some(texture) = deck.thumbs.get(&index) {
                let tint = if slide.hidden { Color32::from_white_alpha(110) } else { Color32::WHITE };
                painter.image(texture.id(), area, whole(), tint);
            }
            if slide.hidden {
                painter.text(area.center(), Align2::CENTER_CENTER, "非表示スライド", FontId::proportional(12.0), INK);
            }
            let stroke = if selected { Stroke::new(2.5, ACCENT) } else { Stroke::new(1.0, RULE) };
            painter.rect_stroke(area, 0.0, stroke, StrokeKind::Outside);
            if response.clicked() {
                chosen = Some(index);
            }
        }
    });
    deck.reveal = false;
    if let Some(index) = chosen {
        go(deck, index);
        deck.reveal = false;
    }
}

fn deck_bar(ui: &mut Ui, rect: Rect, deck: &mut Deck, notes: &[String], error: Option<&str>) {
    let shown = deck.asked.map_or(1.0, |(_, scale)| scale / ui.ctx().pixels_per_point());
    let mut zoom = deck.zoom;
    let mut full = false;
    let place = format!("{} / {}", deck.index + 1, deck.slides.len());
    bottom_bar(
        ui,
        rect,
        notes,
        error,
        |ui| {
            full = ui.button("全画面 (F5)").clicked();
            if ui.button("画面に合わせる").clicked() {
                zoom = None;
            }
            if ui.button("＋").clicked() {
                zoom = Some(zoom_step(shown, true));
            }
            ui.label(format!("{:.0}%", shown * 100.0));
            if ui.button("－").clicked() {
                zoom = Some(zoom_step(shown, false));
            }
        },
        |ui| {
            ui.label(place);
        },
    );
    if zoom.is_none() {
        deck.pan = Vec2::ZERO;
    }
    deck.zoom = zoom;
    if full {
        deck.full = true;
        deck.zoom = None;
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
    }
}

#[cfg(test)]
mod ui_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn column_names() {
        for (index, name) in [(0, "A"), (25, "Z"), (26, "AA"), (701, "ZZ"), (702, "AAA"), (16383, "XFD")] {
            assert_eq!(column_name(index), name);
        }
    }
}
