//! アプリのアイコンを描き、Windows 用の exe に埋め込む。
//!
//! 画像ファイルを持たずに済むよう、アイコンはここでコードとして描く。
//! - `OUT_DIR/icon.ico`  : exe に埋め込むアイコン(16〜256px)
//! - `OUT_DIR/icon.rgba` : 窓のアイコン(64px, RGBA)。main.rs が読み込む
//! - `OUT_DIR/icon32.rgba` : タスクトレイのアイコン(32px, RGBA)。tray.rs が読み込む

use std::path::{Path, PathBuf};

/// 窓のアイコンの大きさ(px)。main.rs と合わせる。
const WINDOW_ICON: u32 = 64;
/// タスクトレイのアイコンの大きさ(px)。tray.rs と合わせる。
const TRAY_ICON: u32 = 32;
const ICON_SIZES: [u32; 7] = [16, 20, 24, 32, 48, 64, 256];

/// 「re」シリーズ共通の印を重ねる、いちばん小さいアイコン(px)。これより小さいと文字が読めない。
const BADGE_MIN: u32 = 64;
/// 印を重ねる場所。右下に、幅の 40%。
const BADGE: (f32, f32, f32, f32) = (153.6, 153.6, 256.0, 256.0);
/// 印の形(頭、r、e と尻尾)。256 を一辺とする SVG のパスで、使う命令は M C H V Z だけ。
/// 正本は https://github.com/reyo1ko/reBrand の re-mark-small.svg (1.1.0)。ここでは形を変えない。
const MARK: [&str; 3] = [
    "M57.1 129.47C57.4 124.26 55 120.6 49 120C46 119.8 43.5 119.7 41 119.1C29 116.6 21 109.6 17 100C15.7 97 16.3 95 18.2 93.3C21 91 23.5 89.5 25.5 87.5C27.5 78 33.5 71 43 66.5C43 56 44.5 47 47.5 39C48.7 35.7 51.5 35.3 53.5 38C58.5 44 63 50 67 56C71 55.5 74 55.5 77.5 56C80 49 83 43 86.5 37.8C88.3 35.3 91 35.5 92.3 38.3C96.5 45.5 99.5 53.5 101.5 62C115.04 72.84 124.96 87.54 129.95 104.16C103.09 101.15 76.31 110.45 57.1 129.47Z",
    "M111.45 119.5C93.43 121.59 76.8 130.24 64.73 143.79C52.67 157.34 46 174.85 46 193V204.5C46 209 44.2 209.8 41.2 211.4C35.6 214.6 36 220 41.6 220H59.23C61.85 220 64 217.85 64 215.23V193C64 181.72 67.41 170.7 73.77 161.39C80.14 152.08 89.17 144.91 99.68 140.82C100.29 140.59 100.8 140.16 101.14 139.6C104.57 134.04 108.82 128.98 113.72 124.65C114.36 124.1 114.73 123.3 114.74 122.45C114.75 121.6 114.39 120.8 113.76 120.23C113.13 119.67 112.29 119.4 111.45 119.5Z",
    "M146 220C134.75 220 124.28 215.13 116.67 206.83C109 198.47 104.9 187.39 104.9 176C104.9 162.16 109.96 148.76 119.35 138.68C128.67 128.69 141.39 122.9 155 122.9C164.09 122.9 173.57 125.14 181.23 130.17C188.64 135.04 194.1 142.56 194.1 151.68C194.1 168.06 180.12 180.45 164 180.45H126.91C125.98 180.45 125.1 180.89 124.55 181.64C123.99 182.38 123.82 183.35 124.09 184.24C127.01 194.08 135.41 202 146 202H180.9C193.3 202 205.04 196.4 212.84 186.77C220.64 177.13 223.68 164.48 221.1 152.35C218.52 140.23 210.61 129.91 199.56 124.28C196.69 122.82 194.83 119.94 194.66 116.73C194.49 113.52 196.05 110.46 198.74 108.71C201.44 106.96 204.87 106.78 207.73 108.24C223.62 116.34 235 131.17 238.71 148.61C242.42 166.05 238.05 184.24 226.83 198.09C215.61 211.95 198.73 220 180.9 220ZM129.98 162.45C128.94 162.45 127.98 161.9 127.45 161.01C126.91 160.11 126.89 159.01 127.39 158.09C132.96 147.86 143.2 140.9 155 140.9C160.58 140.9 166.61 142.11 171.34 145.21C173.43 146.59 176.1 148.92 176.1 151.68C176.1 158.11 170.09 162.45 164 162.45Z",
];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR がありません"));
    std::fs::write(out.join("icon.rgba"), draw(WINDOW_ICON, false)).expect("icon.rgba を書けません");
    std::fs::write(out.join("icon32.rgba"), draw(TRAY_ICON, false)).expect("icon32.rgba を書けません");
    let ico = out.join("icon.ico");
    std::fs::write(&ico, icon_file()).expect("icon.ico を書けません");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed(&ico);
    }
}

fn embed(ico: &Path) {
    let mut res = winresource::WindowsResource::new();
    res.set_icon(ico.to_str().expect("OUT_DIR に使えない文字があります"));
    res.set("FileDescription", "Office Peek");
    res.set("ProductName", "Office Peek");
    res.compile().expect("アイコンを exe に埋め込めません");
}

/// 複数の大きさを収めた .ico。慣例どおり 256px だけ PNG、ほかは BMP 形式で収める
/// (小さい PNG を読めない古い部品があるため)。
fn icon_file() -> Vec<u8> {
    let images: Vec<(u32, Vec<u8>)> = ICON_SIZES
        .iter()
        .map(|&s| {
            let rgba = draw(s, s >= BADGE_MIN);
            (s, if s >= 256 { png(s, &rgba) } else { bitmap(s, &rgba) })
        })
        .collect();
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(images.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * images.len() as u32;
    for (size, data) in &images {
        let side = if *size >= 256 { 0 } else { *size as u8 };
        out.extend_from_slice(&[side, side, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes()); // 色平面
        out.extend_from_slice(&32u16.to_le_bytes()); // 色深度
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for (_, data) in &images {
        out.extend_from_slice(data);
    }
    out
}

/// .ico 用の BMP: ヘッダー、下の行からの BGRA、1bit の透過マスク(4バイト境界)。
fn bitmap(size: u32, rgba: &[u8]) -> Vec<u8> {
    let mask_stride = (size as usize).div_ceil(32) * 4;
    let mut out = Vec::new();
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&(size * 2).to_le_bytes()); // 色とマスクの2枚分
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&[0; 24]);
    for row in (0..size as usize).rev() {
        for pixel in rgba[row * size as usize * 4..][..size as usize * 4].chunks_exact(4) {
            out.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
        }
    }
    for row in (0..size as usize).rev() {
        let mut line = vec![0u8; mask_stride];
        for x in 0..size as usize {
            if rgba[(row * size as usize + x) * 4 + 3] == 0 {
                line[x / 8] |= 0x80 >> (x % 8);
            }
        }
        out.extend_from_slice(&line);
    }
    out
}

fn png(size: u32, rgba: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, size, size);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("PNG を作れません");
    writer.write_image_data(rgba).expect("PNG を作れません");
    writer.finish().expect("PNG を作れません");
    out
}

/// 角丸の緑の下地に、表(Excel)と帯(PowerPoint)を載せた白い紙。
/// 座標は 256 を一辺とする単位で書き、`size` px に縮めて 4×4 の標本で滑らかにする。
/// `badge` なら右下に印を重ねる。印は細かいので 8×8 の標本にする。
/// 窓とトレイのアイコンは、Windows がさらに縮めて使うので印を付けない。
fn draw(size: u32, badge: bool) -> Vec<u8> {
    let samples: u32 = if badge { 8 } else { 4 };
    let mark = if badge { mark_edges() } else { Vec::new() };
    // 標本の行ごとに、印の輪郭と交わる x を先に求めておく
    let crossings: Vec<Vec<f32>> = (0..size * samples)
        .map(|row| mark_crossings(&mark, (row as f32 + 0.5) / samples as f32 * 256.0 / size as f32))
        .collect();
    let unit = 256.0 / size as f32;
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let mut sum = [0.0f32; 4];
            for sy in 0..samples {
                for sx in 0..samples {
                    let x = (px as f32 + (sx as f32 + 0.5) / samples as f32) * unit;
                    let y = (py as f32 + (sy as f32 + 0.5) / samples as f32) * unit;
                    let [r, g, b, a] = badge
                        .then(|| paint_badge(x, y, &crossings[(py * samples + sy) as usize]))
                        .flatten()
                        .unwrap_or_else(|| paint(x, y, size));
                    sum[0] += r * a;
                    sum[1] += g * a;
                    sum[2] += b * a;
                    sum[3] += a;
                }
            }
            let n = (samples * samples) as f32;
            let alpha = sum[3] / n;
            for c in 0..3 {
                let value = if sum[3] > 0.0 { sum[c] / sum[3] } else { 0.0 };
                rgba.push((value * 255.0).round().clamp(0.0, 255.0) as u8);
            }
            rgba.push((alpha * 255.0).round().clamp(0.0, 255.0) as u8);
        }
    }
    rgba
}

/// 印の輪郭を短い線分に分け、アイコンの座標に置いたもの。
fn mark_edges() -> Vec<[(f32, f32); 2]> {
    // 下地の中央に 86% の大きさで置く(re-badge.svg と同じ)
    let scale = (BADGE.2 - BADGE.0) / 256.0;
    let place = |(x, y): (f32, f32)| {
        (BADGE.0 + ((x - 128.0) * 0.86 + 128.0) * scale, BADGE.1 + ((y - 128.0) * 0.86 + 128.0) * scale)
    };
    let mut edges = Vec::new();
    for path in MARK {
        let spaced: String =
            path.chars().flat_map(|c| if c.is_ascii_alphabetic() { vec![' ', c, ' '] } else { vec![c] }).collect();
        let mut tokens = spaced.split_whitespace().peekable();
        let (mut command, mut start, mut at) = ("", (0.0, 0.0), (0.0, 0.0));
        while let Some(token) = tokens.peek() {
            if token.starts_with(|c: char| c.is_ascii_alphabetic()) {
                command = tokens.next().unwrap();
            }
            let mut number = || tokens.next().and_then(|t| t.parse::<f32>().ok()).expect("印のパスを読めません");
            let from = at;
            match command {
                "M" => {
                    start = (number(), number());
                    at = start;
                    continue;
                }
                "C" => {
                    let [b, c, d] = [0; 3].map(|_| (number(), number()));
                    const STEPS: u32 = 16;
                    for i in 1..=STEPS {
                        let t = i as f32 / STEPS as f32;
                        let u = 1.0 - t;
                        let bezier = |a: f32, b: f32, c: f32, d: f32| {
                            u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
                        };
                        let next = (bezier(from.0, b.0, c.0, d.0), bezier(from.1, b.1, c.1, d.1));
                        edges.push([place(at), place(next)]);
                        at = next;
                    }
                    continue;
                }
                "H" => at.0 = number(),
                "V" => at.1 = number(),
                "Z" => at = start,
                _ => panic!("印のパスに使えない命令があります: {command}"),
            }
            edges.push([place(from), place(at)]);
        }
    }
    edges
}

fn mark_crossings(edges: &[[(f32, f32); 2]], y: f32) -> Vec<f32> {
    edges
        .iter()
        .filter(|[a, b]| (a.1 <= y) != (b.1 <= y))
        .map(|[a, b]| a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0))
        .collect()
}

/// 印の1点の色。白縁つきの黒い角丸に、白い印。印の外なら `None`。
fn paint_badge(x: f32, y: f32, crossings: &[f32]) -> Option<[f32; 4]> {
    let (x0, y0, x1, y1) = BADGE;
    let unit = (x1 - x0) / 256.0;
    if !inside_rounded(x, y, BADGE, 68.0 * unit) {
        return None;
    }
    let edge = 10.0 * unit;
    let on_ground = inside_rounded(x, y, (x0 + edge, y0 + edge, x1 - edge, y1 - edge), 58.0 * unit);
    // 左側で輪郭と奇数回交われば、印の内側
    let on_mark = crossings.iter().filter(|&&c| c < x).count() % 2 == 1;
    let [r, g, b] = if on_ground && !on_mark { rgb(0x22_22_22) } else { [1.0; 3] };
    Some([r, g, b, 1.0])
}

fn rgb(hex: u32) -> [f32; 3] {
    [(hex >> 16) as f32 / 255.0, ((hex >> 8) & 0xFF) as f32 / 255.0, (hex & 0xFF) as f32 / 255.0]
}

fn inside_rounded(x: f32, y: f32, (x0, y0, x1, y1): (f32, f32, f32, f32), radius: f32) -> bool {
    let cx = x.clamp(x0 + radius, x1 - radius);
    let cy = y.clamp(y0 + radius, y1 - radius);
    (x - cx).powi(2) + (y - cy).powi(2) <= radius * radius && x >= x0 && x <= x1 && y >= y0 && y <= y1
}

fn inside(x: f32, y: f32, (x0, y0, x1, y1): (f32, f32, f32, f32)) -> bool {
    x >= x0 && x < x1 && y >= y0 && y < y1
}

/// 1点の色(RGBA, 0〜1)。小さいアイコンでは細部を省き、太めの線にする。
fn paint(x: f32, y: f32, size: u32) -> [f32; 4] {
    let small = size <= 24;
    let with = |c: [f32; 3]| [c[0], c[1], c[2], 1.0];

    // 下地: 角丸の緑(上ほど少し明るい)
    if !inside_rounded(x, y, (8.0, 8.0, 248.0, 248.0), 52.0) {
        return [0.0; 4];
    }
    let top = rgb(0x24_8A_69);
    let bottom = rgb(0x15_5A_44);
    let t = ((y - 8.0) / 240.0).clamp(0.0, 1.0);
    let ground = [0, 1, 2].map(|c| top[c] + (bottom[c] - top[c]) * t);

    // 紙: 右上を折った白い紙
    let (left, upper, right, lower) = if small { (52.0, 36.0, 204.0, 220.0) } else { (60.0, 40.0, 196.0, 216.0) };
    let fold = if small { 0.0 } else { 40.0 };
    let on_paper = inside(x, y, (left, upper, right, lower)) && (x - (right - fold)) + (upper + fold - y) <= fold;
    if !on_paper {
        // 紙の影
        if inside(x, y, (left + 6.0, upper + 8.0, right + 6.0, lower + 8.0)) {
            return with(ground.map(|v| v * 0.78));
        }
        return with(ground);
    }
    // 折り返し部分: 角の正方形の左下半分
    if fold > 0.0 && x >= right - fold && y <= upper + fold && x - (right - fold) <= y - upper {
        return with(rgb(0xC9_D6_D0));
    }

    let accent = rgb(0x1B_6E_53);
    let line = rgb(0x8F_A8_9E);
    let pad = if small { 22.0 } else { 20.0 };
    let (l, r) = (left + pad, right - pad);
    // 上の帯(スライドの表題)
    let band = if small { (upper + 22.0, upper + 62.0) } else { (upper + 26.0, upper + 58.0) };
    if inside(x, y, (l, band.0, r, band.1)) {
        return with(accent);
    }
    // 下の表(Excel)
    let (table_top, table_bottom) = (band.1 + if small { 18.0 } else { 20.0 }, lower - pad);
    let stroke = if small { 12.0 } else { 6.0 };
    let rows = if small { 2 } else { 4 };
    if inside(x, y, (l, table_top, r, table_bottom)) {
        let step = (table_bottom - table_top) / rows as f32;
        let on_row = (0..=rows).any(|i| (y - (table_top + step * i as f32)).abs() <= stroke / 2.0);
        let split = l + (r - l) * 0.38;
        let on_col = [l, split, r].iter().any(|c| (x - c).abs() <= stroke / 2.0);
        if on_row || on_col {
            return with(line);
        }
        // 見出し列は薄い緑
        if x < split && !small {
            return with(rgb(0xE4_EF_EA));
        }
    }
    with([1.0, 1.0, 1.0])
}
