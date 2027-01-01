//! xlsx / pptx / xls / ppt / PDF を読み込み、画像(RGBA)に描く部品。
//!
//! 画面のライブラリには依存しない。reOfficePeak (egui) と reExplorer (gpui) が使う。
//! PDF と旧形式(.xls / .ppt)・パスワード付きは、feature の `pdf` と `legacy` で外せる。
//! `engine::Engine` は専用のスレッドで動き、結果を `events` に返す。

pub mod drawings;
pub mod engine;
pub mod fonts;
#[cfg(feature = "pdf")]
pub mod pdf;
