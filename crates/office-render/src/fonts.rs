//! PCに入っているフォントを探して描画エンジンへ渡す。
//!
//! 資料は「游ゴシック」「Yu Gothic」「ＭＳ Ｐゴシック」のように、同じ書体を
//! 日本語名・英語名・全角名で指定してくる。フォントファイル側の全言語の名前を
//! 正規化して索引にし、どの書き方でも同じファイルにたどり着くようにする。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use betteroffice_pptx::fonts::{
    FontError, FontFaceHandle, FontProvider, LastResortOffice,
};
use unicode_normalization::UnicodeNormalization;

#[derive(Clone)]
struct Face {
    path: PathBuf,
    index: u32,
    weight: u16,
    italic: bool,
    /// 可変フォントは既定の太さが極細のことがあるので、静的フォントを優先する。
    variable: bool,
}

pub struct SystemFonts {
    /// 正規化した名前 -> その名前を持つ書体
    by_name: HashMap<String, Vec<Arc<Face>>>,
}

fn normalize(name: &str) -> String {
    name.nfkc()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

fn font_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if cfg!(windows) {
        let windir = std::env::var_os("WINDIR").unwrap_or_else(|| r"C:\Windows".into());
        dirs.push(Path::new(&windir).join("Fonts"));
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            // ユーザー単位のインストール先と、Officeのクラウドフォント
            dirs.push(Path::new(&local).join(r"Microsoft\Windows\Fonts"));
            dirs.push(Path::new(&local).join(r"Microsoft\FontCache\4\CloudFonts"));
        }
    } else {
        dirs.push("/usr/share/fonts".into());
        dirs.push("/usr/local/share/fonts".into());
    }
    dirs
}

fn collect_files(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if depth > 0 {
                collect_files(&path, depth - 1, out);
            }
            continue;
        }
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if ["ttf", "ttc", "otf", "otc"]
            .iter()
            .any(|known| ext.eq_ignore_ascii_case(known))
        {
            out.push(path);
        }
    }
}

impl SystemFonts {
    pub fn scan() -> Self {
        let mut files = Vec::new();
        for dir in font_dirs() {
            collect_files(&dir, 5, &mut files);
        }
        let mut by_name: HashMap<String, Vec<Arc<Face>>> = HashMap::new();
        for path in files {
            let Ok(file) = std::fs::File::open(&path) else {
                continue;
            };
            // SAFETY: 名前表を読む間だけの読み取り専用マップ。フォントファイルは
            // OSが管理しており、この間に切り詰められることは想定しない。
            let Ok(data) = (unsafe { memmap2::Mmap::map(&file) }) else {
                continue;
            };
            for index in 0..ttf_parser::fonts_in_collection(&data).unwrap_or(1) {
                let Ok(face) = ttf_parser::Face::parse(&data, index) else {
                    continue;
                };
                let entry = Arc::new(Face {
                    path: path.clone(),
                    index,
                    weight: face.weight().to_number(),
                    italic: face.is_italic(),
                    variable: face.is_variable(),
                });
                let mut names: Vec<String> = face
                    .names()
                    .into_iter()
                    // 1: ファミリー名, 4: フルネーム, 6: PostScript名(PDFが使う), 16: 上位ファミリー名
                    .filter(|n| matches!(n.name_id, 1 | 4 | 6 | 16))
                    .filter_map(|n| n.to_string())
                    .map(|n| normalize(&n))
                    .filter(|n| !n.is_empty())
                    .collect();
                names.sort();
                names.dedup();
                for name in names {
                    by_name.entry(name).or_default().push(entry.clone());
                }
            }
        }
        Self { by_name }
    }

    fn find(&self, family: &str, bold: bool, italic: bool) -> Option<Arc<Face>> {
        let want: i32 = if bold { 700 } else { 400 };
        self.by_name
            .get(&normalize(family))?
            .iter()
            .min_by_key(|f| {
                (
                    f.variable,
                    f.italic != italic,
                    (i32::from(f.weight) - want).abs(),
                )
            })
            .cloned()
    }

    /// `label` は代替の報告に使われる名前。
    fn handle(&self, family: &str, label: &str, bold: bool, italic: bool) -> Option<FontFaceHandle> {
        let face = self.find(family, bold, italic)?;
        let (path, index) = (face.path.clone(), face.index);
        Some(FontFaceHandle::new(
            label,
            face.weight >= 600,
            face.italic,
            move || load_face(&path, index),
        ))
    }

    fn first(&self, families: &[&str], bold: bool, italic: bool) -> Option<FontFaceHandle> {
        families
            .iter()
            .find_map(|family| self.handle(family, family, bold, italic))
    }

    /// 書体名から、フォントファイルとその中の番号を返す(PDFの描画用)。
    pub fn locate(&self, family: &str, bold: bool, italic: bool) -> Option<(PathBuf, u32)> {
        let face = self.find(family, bold, italic)?;
        Some((face.path.clone(), face.index))
    }

    /// 日本語の代わりの書体(明朝・等幅・ゴシックの順に選ぶ)と、その名前。
    pub fn locate_japanese(&self, serif: bool, mono: bool, bold: bool) -> Option<(PathBuf, u32, &'static str)> {
        let families = if mono {
            MONO_JP
        } else if serif {
            SERIF_JP
        } else {
            SANS_JP
        };
        families.iter().chain(SANS_JP).find_map(|family| {
            let (path, index) = self.locate(family, bold, false)?;
            Some((path, index, *family))
        })
    }
}

const SANS_JP: &[&str] = &["Yu Gothic", "Meiryo", "MS PGothic", "Noto Sans CJK JP", "IPAPGothic"];
const SERIF_JP: &[&str] = &["Yu Mincho", "MS PMincho", "Noto Serif CJK JP", "MS PGothic"];
const MONO_JP: &[&str] = &["MS Gothic", "BIZ UDGothic", "Noto Sans Mono CJK JP"];

/// 名前から書体の系統を推定し、似た見た目の代替候補を返す。
fn similar(family: &str) -> &'static [&'static str] {
    let n = normalize(family);
    let has = |keys: &[&str]| keys.iter().any(|k| n.contains(k));
    match n.as_str() {
        "calibri" | "calibrilight" | "aptos" | "aptosdisplay" | "aptosnarrow" => {
            return &["Calibri", "Carlito", "Segoe UI", "Arial", "Liberation Sans"];
        }
        "cambria" => return &["Cambria", "Caladea", "Times New Roman", "Liberation Serif"],
        "msgothic" => return MONO_JP,
        "helvetica" | "helveticaneue" | "arial" => return &["Arial", "Liberation Sans"],
        "times" | "timesnewroman" => return &["Times New Roman", "Liberation Serif"],
        "couriernew" | "courier" | "consolas" => {
            return &["Consolas", "Courier New", "Liberation Mono"];
        }
        _ => {}
    }
    if has(&["明朝", "mincho", "serifcjk", "serifjp", "教科書", "楷書"]) {
        SERIF_JP
    } else if has(&["ゴシック", "gothic", "メイリオ", "meiryo", "ヒラギノ", "hiragino", "丸ゴ", "sansjp", "sanscjk", "ポップ"])
    {
        SANS_JP
    } else {
        &[]
    }
}

impl FontProvider for SystemFonts {
    fn resolve_family(&self, family: &str, bold: bool, italic: bool) -> Option<FontFaceHandle> {
        self.handle(family, family.trim(), bold, italic)
            .or_else(|| self.first(similar(family), bold, italic))
    }

    fn resolve_script_fallback(
        &self,
        script: &str,
        bold: bool,
        italic: bool,
    ) -> Option<FontFaceHandle> {
        let families: &[&str] = match script {
            "cjk-jp" => SANS_JP,
            "cjk-kr" => &["Malgun Gothic", "Noto Sans CJK KR"],
            "cjk-sc" => &["Microsoft YaHei", "SimSun", "Noto Sans CJK SC"],
            "cjk-tc" => &["Microsoft JhengHei", "MingLiU", "Noto Sans CJK TC"],
            _ => &["Segoe UI", "Arial", "Noto Sans"],
        };
        self.first(families, bold, italic)
    }

    fn resolve_family_script_fallback(
        &self,
        family: &str,
        script: &str,
        bold: bool,
        italic: bool,
    ) -> Option<FontFaceHandle> {
        // 明朝系・セリフ系の指定なら、和文も明朝で補う
        let n = normalize(family);
        let serif = ["明朝", "mincho", "times", "century", "cambria", "garamond", "georgia"]
            .iter()
            .any(|k| n.contains(k));
        if serif && script == "cjk-jp" {
            return self.first(SERIF_JP, bold, italic);
        }
        self.resolve_script_fallback(script, bold, italic)
    }

    fn resolve_glyph_fallback(
        &self,
        _family: &str,
        bold: bool,
        italic: bool,
        _office: LastResortOffice,
    ) -> Option<FontFaceHandle> {
        self.first(
            &["Segoe UI Symbol", "MS Gothic", "Noto Sans CJK JP", "DejaVu Sans"],
            bold,
            italic,
        )
    }

    fn resolve_last_resort(
        &self,
        _family: &str,
        bold: bool,
        italic: bool,
        _office: LastResortOffice,
    ) -> FontFaceHandle {
        self.first(&["Yu Gothic", "Meiryo", "MS PGothic", "Segoe UI", "Arial", "Noto Sans CJK JP", "DejaVu Sans"], bold, italic)
            .unwrap_or_else(|| {
                // フォントが1つも無い環境。エンジン側の内蔵フォントに任せる。
                FontFaceHandle::new("(none)", false, false, || {
                    Err(FontError::InvalidFontData("使えるフォントがありません".into()))
                })
            })
    }
}

fn load_face(path: &Path, index: u32) -> Result<Vec<u8>, FontError> {
    let data = std::fs::read(path).map_err(|source| FontError::Io {
        path: path.to_owned(),
        source,
    })?;
    if !data.starts_with(b"ttcf") {
        return Ok(data);
    }
    extract_from_collection(&data, index)
        .ok_or_else(|| FontError::InvalidFontData(format!("{} #{index}", path.display())))
}

/// 描画エンジンはTTCの先頭書体しか読めないので、目的の書体だけを
/// 単体のTTF/OTFとして組み立て直す(MS Pゴシックは2番目に入っている)。
fn extract_from_collection(data: &[u8], index: u32) -> Option<Vec<u8>> {
    let u32_at = |at: usize| Some(u32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?));
    if index >= u32_at(8)? {
        return None;
    }
    let base = u32_at(12 + index as usize * 4)? as usize;
    let count = u16::from_be_bytes(data.get(base + 4..base + 6)?.try_into().ok()?) as usize;
    let directory = 12 + count * 16;
    let mut out = data.get(base..base + directory)?.to_vec();
    for i in 0..count {
        let record = base + 12 + i * 16;
        let offset = u32_at(record + 8)? as usize;
        let length = u32_at(record + 12)? as usize;
        let table = data.get(offset..offset.checked_add(length)?)?;
        let at = u32::try_from(out.len()).ok()?;
        out[12 + i * 16 + 8..12 + i * 16 + 12].copy_from_slice(&at.to_be_bytes());
        out.extend_from_slice(table);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_width_and_half_width_names_match() {
        assert_eq!(normalize("ＭＳ Ｐゴシック"), normalize("MS Pゴシック"));
        assert_eq!(normalize("Yu Gothic"), "yugothic");
    }

    #[test]
    fn every_collection_face_survives_extraction() {
        let fonts = SystemFonts::scan();
        let mut seen = 0;
        for face in fonts.by_name.values().flatten() {
            let bytes = load_face(&face.path, face.index).unwrap();
            let parsed = ttf_parser::Face::parse(&bytes, 0).unwrap();
            assert_eq!(parsed.weight().to_number(), face.weight);
            seen += 1;
            if seen > 60 {
                break;
            }
        }
    }
}
