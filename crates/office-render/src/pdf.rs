//! PDF を開いて、1ページずつ画像にする。
//!
//! PDF に埋め込まれていないフォントは、このPCのフォントから同じ名前のものを探す。
//! 見つからない日本語の書体は、游ゴシックなどの日本語フォントで代わりに描く。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use hayro::hayro_interpret::font::{FallbackFontQuery, FontData, FontQuery};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::{DecryptionError, LoadPdfError, Pdf};
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings};

use crate::fonts::SystemFonts;

/// PDF の 1pt は 1/72 インチ、画面の 1px は 1/96 インチ。
const PX_PER_PT: f32 = 96.0 / 72.0;

pub struct PdfDocument {
    pdf: Pdf,
    settings: InterpreterSettings,
    /// 代わりのフォントで描いた書体の報告(描くたびに集め直す)。
    substitutions: Arc<Mutex<Vec<String>>>,
}

/// 開けなかった理由。`locked` はパスワードがあれば開けるかもしれないとき。
pub struct PdfError {
    pub message: String,
    pub locked: bool,
}

impl PdfDocument {
    pub fn open(bytes: Vec<u8>, password: Option<&str>, fonts: Arc<SystemFonts>) -> Result<Self, PdfError> {
        let pdf = Pdf::new_with_password(bytes, password.unwrap_or("")).map_err(|e| match e {
            LoadPdfError::Decryption(DecryptionError::PasswordProtected) => PdfError {
                message: if password.is_some() { "パスワードが違います" } else { "パスワードがかかっています" }.into(),
                locked: true,
            },
            LoadPdfError::Decryption(_) => PdfError {
                message: "このPDFの暗号化方式には対応していません".into(),
                locked: false,
            },
            LoadPdfError::Invalid => PdfError { message: "PDFファイルが壊れているため開けません".into(), locked: false },
        })?;
        if pdf.pages().is_empty() {
            return Err(PdfError { message: "ページが1枚もありません".into(), locked: false });
        }
        let substitutions = Arc::new(Mutex::new(Vec::new()));
        let resolver = Resolver { fonts, files: Mutex::default(), substitutions: substitutions.clone() };
        let settings = InterpreterSettings {
            font_resolver: Arc::new(move |query| resolver.resolve(query)),
            ..Default::default()
        };
        Ok(Self { pdf, settings, substitutions })
    }

    pub fn pages(&self) -> usize {
        self.pdf.pages().len()
    }

    /// ページの大きさ(px)。
    pub fn page_size(&self, index: usize) -> Option<(f32, f32)> {
        let (width, height) = self.pdf.pages().get(index)?.render_dimensions();
        Some((width * PX_PER_PT, height * PX_PER_PT))
    }

    /// 1ページを RGBA で描く。長い辺は `max_side` px までに抑える。
    pub fn render(&self, index: usize, scale: f32, max_side: f32) -> Option<(usize, usize, Vec<u8>, Vec<String>)> {
        let page = self.pdf.pages().get(index)?;
        let (width, height) = page.render_dimensions();
        let scale = (scale * PX_PER_PT).min(max_side / width.max(height).max(1.0));
        self.substitutions.lock().unwrap_or_else(PoisonError::into_inner).clear();
        let pixmap = hayro::render(
            page,
            &RenderCache::new(),
            &self.settings,
            &RenderSettings::default(),
            // 白地に描くので、乗算済みのアルファでもそのまま普通の RGBA になる
            &PixmapSettings { x_scale: scale, y_scale: scale, bg_color: WHITE },
        );
        let notes = std::mem::take(&mut *self.substitutions.lock().unwrap_or_else(PoisonError::into_inner));
        Some((
            usize::from(pixmap.width()),
            usize::from(pixmap.height()),
            pixmap.data_as_u8_slice().to_vec(),
            notes,
        ))
    }
}

struct Resolver {
    fonts: Arc<SystemFonts>,
    /// 一度開いたフォントファイルは使い回す。
    files: Mutex<HashMap<PathBuf, FontData>>,
    substitutions: Arc<Mutex<Vec<String>>>,
}

impl Resolver {
    fn resolve(&self, query: &FontQuery) -> Option<(FontData, u32)> {
        let query = match query {
            // 標準の14書体は描画部品に入っているものを使う
            FontQuery::Standard(font) => return Some(font.get_font_data()),
            FontQuery::Fallback(query) => query,
        };
        for name in names(query) {
            if let Some((path, index)) = self.fonts.locate(&name, query.is_bold, query.is_italic) {
                if let Some(data) = self.load(path) {
                    return Some((data, index));
                }
            }
        }
        let wanted = names(query).into_iter().next().unwrap_or_else(|| "(名前なし)".into());
        // 文字集合の指定がある書体は、ほぼ日本語などの CJK フォント
        if query.character_collection.is_some() {
            let found = self.fonts.locate_japanese(query.is_serif, query.is_fixed_pitch, query.is_bold);
            if let Some((path, index, used)) = found {
                if let Some(data) = self.load(path) {
                    self.report(format!("フォント「{wanted}」が無いため「{used}」で表示"));
                    return Some((data, index));
                }
            }
        }
        let standard = query.pick_standard_font();
        self.report(format!("フォント「{wanted}」が無いため標準の書体で表示"));
        Some(standard.get_font_data())
    }

    fn load(&self, path: PathBuf) -> Option<FontData> {
        let mut files = self.files.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(data) = files.get(&path) {
            return Some(data.clone());
        }
        let file = std::fs::File::open(&path).ok()?;
        // SAFETY: 読み取り専用のマップ。フォントファイルはOSが管理しており、
        // 表示中に書き換えられることは想定しない。
        let map = unsafe { memmap2::Mmap::map(&file) }.ok()?;
        let data: FontData = Arc::new(map);
        files.insert(path, data.clone());
        Some(data)
    }

    fn report(&self, note: String) {
        let mut list = self.substitutions.lock().unwrap_or_else(PoisonError::into_inner);
        if !list.contains(&note) {
            list.push(note);
        }
    }
}

/// PDF の書体名の候補。部分埋め込みの印「ABCDEF+」や「,Bold」「-Italic」を外したものも試す。
fn names(query: &FallbackFontQuery) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for name in [&query.font_family, &query.post_script_name, &query.font_name].into_iter().flatten() {
        let name = match name.split_once('+') {
            Some((tag, rest)) if tag.len() == 6 && tag.chars().all(|c| c.is_ascii_uppercase()) => rest,
            _ => name.as_str(),
        };
        let plain = name.split(',').next().unwrap_or(name);
        let base = ["-BoldItalic", "-Bold", "-Italic", "-Regular"]
            .iter()
            .find_map(|suffix| plain.strip_suffix(suffix))
            .unwrap_or(plain);
        for candidate in [name, plain, base] {
            if !candidate.is_empty() && !out.iter().any(|known| known == candidate) {
                out.push(candidate.to_string());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subset_tags_and_styles_are_removed() {
        let query = FallbackFontQuery {
            post_script_name: Some("ABCDEF+MS-Gothic,Bold".into()),
            ..Default::default()
        };
        assert_eq!(names(&query), ["MS-Gothic,Bold", "MS-Gothic"]);
        let query = FallbackFontQuery { font_name: Some("Arial-BoldMT".into()), ..Default::default() };
        assert_eq!(names(&query), ["Arial-BoldMT"]);
        let query = FallbackFontQuery { font_name: Some("Meiryo-Bold".into()), ..Default::default() };
        assert_eq!(names(&query), ["Meiryo-Bold", "Meiryo"]);
    }
}
