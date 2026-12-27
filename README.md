# reOfficePeak (Office Peek)

xlsx / pptx を表示するだけの、軽量な Windows 用ビューア(試作版)。
元のファイルには書き込みません。通信もしません。インストール不要で、exe 1個で動きます。

## ダウンロード

Releases から `office-peek-0.1.2-windows-x64.zip` を取り、好きな場所に展開して
`office-peek.exe` を起動します。Windows 10 / 11 (64bit) 用です。

## 使い方

- `office-peek.exe` を起動すると、小さな「D&D」の窓が出ます。ここに xlsx / pptx をドロップすると開き、窓が広がります。
- exe のアイコンへ直接ドロップしても、「送る」や「プログラムから開く」で選んでも開けます。
- `office-peek.exe --tray` で起動すると、窓を出さずにタスクトレイに常駐します。
  アイコンの左クリックで「D&D」の窓が開き、右クリックのメニューから常駐を終了できます。
  ログオン時に常駐させたい場合は、`--tray` 付きのショートカットを `shell:startup` に置いてください。

| 操作 | Excel | PowerPoint |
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
- パスワード付きファイル、旧形式 (.xls / .ppt)

## Windows でのビルド

Rust 1.95 以上 (https://rustup.rs) と Visual Studio Build Tools (C++) を入れて、このフォルダで実行します。

    cargo build --release

`target\release\office-peek.exe` ができます。

    cargo test --release

で、窓を出さずに画面の操作(ドロップ・キー・ホイール・クリック)まで確かめます。

## 構成

- `src/main.rs` 窓、操作、画面の描画 (egui)
- `crates/office-render/` 読み込みと描画の部品。画面のライブラリに依存せず、[reExplorer](https://github.com/reyo1ko/reExplorer) のプレビューでも使う
  - `src/engine.rs` 読み込みと描画のスレッド、固定枠と結合セルの合成
  - `src/drawings.rs` Excel の図形・テキストボックスの描画
  - `src/fonts.rs` PC のフォント検索と代替
- `src/tray.rs` タスクトレイ常駐 (`--tray`)
- `src/ui_tests.rs` 画面の操作テスト
- `build.rs` アイコンを描き、exe に埋め込む
- `docs/office-peek-spec.md` 仕様書(全ソースを付録に収録)

描画エンジンは betteroffice-xlsx / betteroffice-pptx 0.7.1 (Apache-2.0)。

## ライセンス

MIT ライセンスです([LICENSE](LICENSE))。
配布用 zip には、exe に組み込んだライブラリのライセンス文を `THIRD-PARTY-LICENSES.txt` として同梱しています。
