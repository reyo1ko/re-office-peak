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

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR がありません"));
    std::fs::write(out.join("icon.rgba"), draw(WINDOW_ICON)).expect("icon.rgba を書けません");
    std::fs::write(out.join("icon32.rgba"), draw(TRAY_ICON)).expect("icon32.rgba を書けません");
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
        .map(|&s| (s, if s >= 256 { png(s, &draw(s)) } else { bitmap(s, &draw(s)) }))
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
fn draw(size: u32) -> Vec<u8> {
    const SAMPLES: u32 = 4;
    let unit = 256.0 / size as f32;
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let mut sum = [0.0f32; 4];
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let x = (px as f32 + (sx as f32 + 0.5) / SAMPLES as f32) * unit;
                    let y = (py as f32 + (sy as f32 + 0.5) / SAMPLES as f32) * unit;
                    let [r, g, b, a] = paint(x, y, size);
                    sum[0] += r * a;
                    sum[1] += g * a;
                    sum[2] += b * a;
                    sum[3] += a;
                }
            }
            let n = (SAMPLES * SAMPLES) as f32;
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
