//! xlsx / pptx / xls / ppt / PDF を読み込み、画像(RGBA)に描く部品。
//!
//! 画面のライブラリには依存しない。reOfficePeak (egui) と reExplorer (gpui) が使う。
//! `engine::Engine` は専用のスレッドで動き、結果を `events` に返す。

pub mod drawings;
pub mod engine;
pub mod fonts;
pub mod pdf;
