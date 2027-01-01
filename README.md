# reOfficePeak (Office Peek)

Excel (xlsx / xls)、PowerPoint (pptx / ppt)、PDF を表示するだけの、軽量な Windows 用ビューア(試作版)。
元のファイルには書き込みません。通信もしません。インストール不要で、exe 1個で動きます。

## ダウンロード

Releases から `office-peek-0.1.3-windows-x64.zip` を取り、好きな場所に展開して
`office-peek.exe` を起動します。Windows 10 / 11 (64bit) 用です。

## 使い方

- `office-peek.exe` を起動すると、小さな「D&D」の窓が出ます。ここにファイルをドロップすると開き、窓が広がります。
- パスワード付きのファイル(xlsx / pptx / PDF)は、パスワードを聞く欄が出ます。入れて Enter で開きます。パスワードはどこにも保存しません。
- PDF は PowerPoint と同じ画面で、ページをスライドのように送って見ます。
- exe のアイコンへ直接ドロップしても、「送る」や「プログラムから開く」で選んでも開けます。
- `office-peek.exe --tray` で起動すると、窓を出さずにタスクトレイに常駐します。
  アイコンの左クリックで「D&D」の窓が開き、右クリックのメニューから常駐を終了できます。
  ログオン時に常駐させたい場合は、`--tray` 付きのショートカットを `shell:startup` に置いてください。

| 操作 | Excel | PowerPoint / PDF |
|---|---|---|
| 移動 | ホイール / ドラッグ / 矢印 / PageUp・Down | ホイール / 矢印 / PageUp・Down / Space |
| 拡大・縮小 | Ctrl+ホイール | Ctrl+ホイール |
| 倍率を戻す | Ctrl+0 (100%) | Ctrl+0 (画面に合わせる) |
| シート切替 | タブ / Ctrl+PageUp・Down | - |
| 全画面 | - | F5 / F11 (Esc で戻る) |

画面右下の「表示の注意」に、代替フォントなど再現できていない点が出ます。

## 表示できないもの

- カラースケール、データバー、アイコンセット(条件付き書式)
- Excel 内の SmartArt、コメント、フォーム部品
- アニメーション、動画、音声
- パスワード付きの旧形式 (.xls / .ppt)。Excel や PowerPoint で xlsx / pptx に保存し直すと開けます
- .xls のグラフ・図形(旧形式は xlsx に変換して表示するため、変換で落ちるものは出ません)
- PDF の文字の選択・検索、しおり、リンク

## Windows でのビルド

Rust 1.95 以上 (https://rustup.rs) と Visual Studio Build Tools (C++) を入れて、このフォルダで実行します。

    cargo build --release

`target\release\office-peek.exe` ができます。

    cargo test --release

で、窓を出さずに画面の操作(ドロップ・キー・ホイール・クリック)まで確かめます。

## 構成

- `src/main.rs` 窓、操作、画面の描画 (egui)
- `crates/office-render/` 読み込みと描画の部品。画面のライブラリに依存せず、[reExplorer](https://github.com/reyo1ko/reExplorer) のプレビューでも使う。PDF と旧形式・パスワード付きへの対応は、feature（`pdf`、`legacy`）で外せる
  - `src/engine.rs` 読み込みと描画のスレッド、固定枠と結合セルの合成
  - `src/drawings.rs` Excel の図形・テキストボックスの描画
  - `src/fonts.rs` PC のフォント検索と代替
  - `src/pdf.rs` PDF の読み込みと描画
  - `tests/` 旧形式・パスワード付き・PDF の見本を開くテスト(見本は `scripts/make_fixtures.ps1` で作り直せる)
- `src/tray.rs` タスクトレイ常駐 (`--tray`)
- `src/ui_tests.rs` 画面の操作テスト
- `build.rs` アイコンを描き、exe に埋め込む
- `docs/office-peek-spec.md` 仕様書(全ソースを付録に収録)

描画エンジンは betteroffice-xlsx / betteroffice-pptx 0.7.1 (Apache-2.0)。
PDF は hayro 0.10、旧形式の変換とパスワードの解除は xxun-gridcraft-xlsx / xxun-ppt / xxun-deckcraft-pptx 0.7.0 (いずれも MIT / Apache-2.0)。

## ライセンス

MIT ライセンスです([LICENSE](LICENSE))。
配布用 zip には、exe に組み込んだライブラリのライセンス文を `THIRD-PARTY-LICENSES.txt` として同梱しています。
