# Office Peek 仕様書

- 対象: Office Peek 0.1.3（試作版、2026-12-24 ビルド。2026-12-27 にアイコン、画面の操作テスト、小さな待ち受けの窓、タスクトレイ常駐を追加。0.1.1 でアイコンに「re」シリーズ共通の印を追加。0.1.2 で描画部分を共通部品 office-render に分け、exe からビルドした PC のユーザー名を除去。0.1.3 でパスワード付きファイル、旧形式の .xls / .ppt、PDF に対応）
- 内容: Excel（xlsx / xls）、PowerPoint（pptx / ppt）、PDF を表示するだけの Windows 用ビューア。Rust 製、exe 1個で動作
- この文書だけで同じものを作り直せるよう、付録に全ソースを収録している

## 0. この文書の使い方（作り直しを頼まれた人・AI へ）

1. **そのまま再現する場合:** 付録Aの各ファイルを、見出しのパスどおりに一字一句変えずに保存し、「8. ビルド」の手順でビルドする。書き直しや「改善」はしない。
2. **変更を加える場合:** まず 1. で現状を復元し、それから変更する。「4. 画面と操作」と「6. 描画エンジンの弱点と補正」は、変更の依頼がない限り維持する。
3. 本文と付録が食い違う場合は、**付録のソースが正**。
4. 「10. 見送った案」は未実装。依頼がない限り作らない。
5. 変更後は「9. 受け入れ確認」を行い、この仕様書（本文と付録の両方）も更新する。

## 1. 目的と範囲

### 目的
- Excel / PowerPoint を起動せずに、資料を素早く見る。
- 見た目の再現を重視する。日本語の業務資料を主な対象とする。

### やること
- `.xlsx` と `.pptx` の表示
- 旧形式の `.xls` と `.ppt` の表示（メモリ上で xlsx / pptx に変換してから表示する）
- PDF の表示（ページをスライドと同じ画面で見る）
- パスワード付きの xlsx / pptx / PDF を、入力したパスワードで開く（パスワードは保存しない）
- ファイルのドラッグ&ドロップ、または起動引数で開く

### やらないこと
- 編集、保存、印刷、検索、セルのコピー
- 元ファイルへの書き込み、通信、設定ファイルやレジストリへの書き込み
- 常駐（例外: `--tray` で起動したときだけタスクトレイに常駐する。4.5 を参照）

## 2. 動作環境

| 項目 | 内容 |
|---|---|
| OS | Windows 10 / 11（64bit） |
| インストール | 不要。Windows 標準の DLL だけを使う |
| 画面描画 | 最初に wgpu（DirectX 12 など）で開き、失敗したら OpenGL（glow）で開き直す |
| 配布サイズ | exe 約56MB（8.1 の方法で 55,507,456 バイト）、zip 約22MB（`dist\office-peek-0.1.3-windows-x64.zip`、22,398,876 バイト。exe、README.md、LICENSE、THIRD-PARTY-LICENSES.txt を同じ名前のフォルダに入れたもの。作り方は 8.3）。0.1.2 までは PDF・旧形式の部品がなく exe 約39MB |
| 署名 | なし（SmartScreen の警告が出ることがある） |

## 3. 起動とファイルを開く動作

| 操作 | 動作 |
|---|---|
| 引数なしで起動 | 小さな待ち受け画面（280×140）を出す |
| `--tray` を付けて起動 | 窓を出さずにタスクトレイに常駐する（4.5） |
| 引数ありで起動（exe へのドロップ、「プログラムから開く」、「送る」） | 1つ目のファイルを直接開く。**2つ目以降は無視** |
| 窓へドロップ | 表示中の資料を置き換えて開く。複数なら最初の1つだけ |
| 何度も起動 | 起動した数だけ独立した窓（プロセス）が開く |

- ファイルは最初に全部メモリへ読み込む。以後、元ファイルには触れない。
- 種類は拡張子ではなく中身で判定する。
  - 先頭 1KB に `%PDF-` があれば PDF。
  - 先頭が `D0 CF 11 E0`（複合ファイル）なら、中身で次の3つに分ける: `EncryptedPackage` があればパスワード付きの xlsx / pptx（暗号を解いて ZIP として開き直す）、Excel 97-2003 の Workbook があれば .xls（xlsx に変換）、PowerPoint 97-2003 なら .ppt（pptx に変換）。
  - それ以外は ZIP として開き、`xl/` があれば Excel、`ppt/` があれば PowerPoint。
- パスワード: 最初はパスワードなしで開く。パスワード付きの xlsx / pptx には、まず Excel の既定のパスワード「VelvetSweatshop」（読み取り専用で保存したファイルに使われる）を黙って試す。それでも開けなければ、パスワードの入力欄を出す（4.1）。入力したパスワードは、開き直す1回だけに使い、画面にも残さない。
- 窓のタイトルは `ファイル名 - reOfficePeak`。ファイルがなければ `reOfficePeak`。（exe の名前と、ファイルの説明「Office Peek」は変えない）

### エラー表示（見出しは「開けませんでした」）

| 状況 | 文言 |
|---|---|
| 読み込み失敗 | ファイルを読めません: （理由） |
| ZIP でない・破損、Word（.doc）など対象外の複合ファイル | Excel / PowerPoint / PDF のファイルではないか、壊れています |
| ZIP だが対象外 | 対応しているのは Excel(.xlsx / .xls)、PowerPoint(.pptx / .ppt)、PDF です |
| パスワード付きの .xls | パスワード付きの旧形式 Excel(.xls)には対応していません。Excel で .xlsx に保存し直すと開けます |
| パスワード付きの .ppt | パスワード付きの旧形式 PowerPoint(.ppt)には対応していません。PowerPoint で .pptx に保存し直すと開けます |
| PowerPoint 95 以前の .ppt | PowerPoint 95 以前のファイルには対応していません |
| .xls / .ppt の解析・変換失敗 | 旧形式の Excel ファイル(.xls)を開けません: （理由）など |
| 暗号化方式が未対応 | このファイルの暗号化方式（方式名）には対応していません / このPDFの暗号化方式には対応していません |
| 暗号化部分の破損 | 暗号化されたファイルが壊れています: （理由） |
| PDF の破損 | PDFファイルが壊れているため開けません |
| PDF にページがない | ページが1枚もありません |
| Excel の解析失敗 | Excelファイルを開けません: （理由） |
| PowerPoint の解析失敗 | PowerPointファイルを開けません: （理由） |
| 表示できるシートがない | 表示できるシートがありません |
| スライドがない | スライドが1枚もありません |
| エンジンの内部異常（panic） | このファイルの処理中に内部エラーが起きました（アプリは落とさない） |

開いた後の描画失敗は、下端のバーに赤字で出す。

パスワードが要るときは、エラーではなくパスワードの入力欄を出す（4.1）。見出しは、パスワードを入れていなければ「パスワードがかかっています」、違っていれば「パスワードが違います」。

## 4. 画面と操作

### 4.1 共通

- 窓の大きさ: 引数なしで起動したときは小さな待ち受けの窓（280×140。タイトル「reOfficePeak」が切れずに出る幅）。資料が開けたら 1280×820 に広げる（左上の位置はそのまま、画面の9割まで）。開けなかったときは小さいまま理由を出す。ファイルを渡して起動したときは最初から 1280×820。最小 280×140。大きさと位置は記憶しない。
- 明るい配色に固定。
- アイコン: 緑の角丸の下地に、表と帯を載せた白い紙。exe のアイコン（エクスプローラー、「送る」、ショートカット）と、窓・タスクバーのアイコンに同じ絵を使う。画像ファイルは持たず、`build.rs` がビルド時に描く（16〜256px の .ico と、窓用の 64px）。exe のアイコンの 64px 以上には、右下に「re」シリーズ共通の印（[reBrand](https://github.com/reyo1ko/reBrand) 1.1.0）を幅の 40% で重ねる。48px 以下と、Windows が縮めて使う窓・トレイのアイコンでは、文字が読めないので付けない。

| 用途 | 色 |
|---|---|
| 紙 | `#FFFFFF` |
| 背景 | `#E9EBEE` |
| バー・見出し | `#F6F7F8` |
| 罫線 | `#D0D4D9` |
| 文字 | `#1F242A` |
| 薄い文字 | `#5B646E` |
| 選択 | `#1B6E53` |
| 注意 | `#9A4B00` |
| エラー | `#B01E1E` |
| 固定枠の線 | `#7A838C` |
| スクロールバー（通常時） | `#AEB5BD` |

- 画面の文字は Yu Gothic UI → Meiryo UI → MS UI Gothic の順で、最初に見つかったものを使う。
- 待ち受け画面: 中央に「D&D」だけを出す。窓の幅が 360 未満のときは、見出し・説明・重ねている間の文字を小さくして収める（開けなかったときの理由も小さな窓に収まる）。
- 読み込み中: 「読み込んでいます…」とファイル名。
- パスワードの入力欄: 中央に見出し（「パスワードがかかっています」または「パスワードが違います」）、その下に伏せ字の入力欄（薄い字で「パスワード」）と「開く」ボタン。入力欄には最初からカーソルがある。Enter か「開く」で開き直す。空のままでは何もしない。小さな待ち受けの窓（280×140）にも収まる（窓の幅が 360 未満なら、見出し14・入力欄の幅160。それ以外は見出し20・幅240）。開けたら窓を広げる。違っていたら入力欄を空にして聞き直す。
- ファイルを窓の上に重ねている間: 白い半透明の幕、緑の枠、「ドロップして開く」。
- 下端に高さ34のバー。再現できていない点があると「表示の注意 N件」が出て、押すと一覧が開く。
- 注意の内容: 代替フォント、表示できない画像の数、未対応の条件付き書式、図形の表示失敗。

### 4.2 Excel

- 上に列名（高さ22）、左に行番号（幅52）、右と下にスクロールバー（幅14）。
- 下端のバー: 左にシートのタブ、右に「－」「倍率」「＋」。倍率を押すと100%に戻る。
- 非表示シート（`hidden` / `veryHidden`）はタブに出さない。
- 開いたときのシートと位置は、ファイルに保存された状態に従う。
- スクロール位置はシートごと、倍率はブック全体で保持する。
- スクロールできる範囲は、使用セルと図・グラフ・図形の右下端（＋40px）まで。

| 操作 | 動作 |
|---|---|
| ホイール / ドラッグ | スクロール |
| 矢印 | 縦40、横80 ずつ移動 |
| PageUp / PageDown | 画面の高さの90%ずつ移動 |
| Home | 左端へ |
| Ctrl+Home / Ctrl+End | 左上 / 右下へ |
| Ctrl+PageUp / Ctrl+PageDown | 前 / 次のシート |
| Ctrl+ホイール | カーソル位置を中心に拡大・縮小（25〜300%） |
| Ctrl+0 | 100% |

### 4.3 PowerPoint と PDF

PDF は PowerPoint と同じ画面・操作で見る（1ページを1枚のスライドとして扱う。非表示のページはない）。ページの大きさは 1pt = 96/72px で表す。全体の縦横比は1ページ目に合わせ、縦横比が2%以上違うページ（縦長の資料の中の横長のページなど）は、描いた結果からそのページの大きさを覚え、そのページだけその縦横比で表示する（一度覚えたら変えない）。

- 左にサムネイル（幅168）と番号、右に大きなスライド。
- 選択中のサムネイルは緑の枠で囲み、見える位置まで自動でスクロールする。
- 非表示スライドはサムネイルを薄くし、「非表示スライド」と重ねる。選択や表示はできる。
- 下端のバー: 左に「現在 / 全体」、右に「－」「倍率」「＋」「画面に合わせる」「全画面 (F5)」。
- 最初は「画面に合わせる」。

| 操作 | 動作 |
|---|---|
| → ↓ PageDown Space Enter | 次のスライド |
| ← ↑ PageUp Backspace | 前のスライド |
| Home / End | 最初 / 最後 |
| ホイール | スライドの高さが画面に収まっていればページ送り、はみ出していれば移動 |
| ドラッグ | はみ出している分を移動 |
| Ctrl+ホイール | カーソル位置を中心に拡大・縮小（10〜400%） |
| Ctrl+0 | 画面に合わせる |
| F5 / F11 | 全画面の切り替え |
| Esc | 全画面を終了（通常表示では何もしない） |
| 全画面中にクリック | 次のスライド |

### 4.4 倍率

- 「＋」「－」の段階: 25, 40, 50, 65, 80, 90, 100, 125, 150, 200, 300%
- Ctrl+ホイールは急に拡大しすぎないよう、egui の拡大率を 0.4 乗して使う。

### 4.5 タスクトレイ常駐（オン・オフ式、最初はオフ）

- `office-peek.exe --tray` で起動したときだけ常駐する。普通に起動したときは常駐しない。
- 窓は出さず、タスクトレイに Office Peek のアイコンを出す。ヒントは「reOfficePeak(クリックで開く)」。
- 左クリック: 小さな待ち受けの窓を、別のプロセスとして開く（何度押しても、押した数だけ独立した窓が開く）。
- 右クリックのメニュー: 「待ち受けの窓を開く」「常駐を終了」。
- 常駐は1つだけ。2つ目の `--tray` はすぐ終了する（名前付きミューテックス `Local\OfficePeekTray`）。
- 設定ファイルやレジストリには書かない。ログオン時に常駐させたい場合は、使う人が `--tray` 付きのショートカットを「スタートアップ」フォルダー（`shell:startup`）に置く。
- Windows 専用。ほかの OS では `--tray` を無視し、待ち受けの窓を出す。

## 5. 構成

| ファイル | 役割 |
|---|---|
| `src/main.rs` | 窓、操作、画面の描画（egui / eframe） |
| `crates/office-render/` | 読み込みと描画の部品（クレート `office-render`）。画面のライブラリに依存せず、reExplorer のプレビューでも使う。PDF と、旧形式・パスワード付きへの対応は、feature の `pdf` と `legacy` で外せる（既定は両方あり。reExplorer は両方外す）。reExplorer はこのリポジトリのコミットを指定して使うので、変更を届けるには reExplorer 側の指定も更新する |
| `crates/office-render/src/engine.rs` | 読み込みと描画のスレッド、固定枠と結合セルの合成 |
| `crates/office-render/src/drawings.rs` | Excel の図形・テキストボックス、図形の読み替え |
| `crates/office-render/src/fonts.rs` | PC のフォント検索、代替、TTC からの取り出し |
| `crates/office-render/src/pdf.rs` | PDF の読み込みと描画、PDF に埋め込まれていないフォントの代替 |
| `crates/office-render/src/lib.rs` | 部品の入口（モジュール宣言） |
| `crates/office-render/tests/formats.rs` | テスト専用。旧形式・パスワード付き・PDF の見本を開いて描く |
| `crates/office-render/tests/fixtures/` | テスト用の見本（バイナリ。付録には収めない）。`book.xls`、`deck.ppt`、`doc.pdf`、パスワード「peek」付きの `locked.xlsx`、`locked.pptx`、`locked.xls`、`locked.pdf` |
| `scripts/make_fixtures.ps1` | 見本を作り直す。Excel・PowerPoint の入った Windows で、COM で作る（BOM 付き UTF-8 で保存する） |
| `scripts/lock_pdf.py` | パスワード付きの PDF（RC4 128bit）を、Python の標準ライブラリだけで作る。`make_fixtures.ps1` から呼ぶ |
| `build.rs` | アイコンを描き、Windows 用の exe に埋め込む |
| `crates/office-render/src/default_theme.xml` | テーマのない xlsx の図形に使う既定テーマ |
| `crates/office-render/examples/render.rs` | 画面なしで描画を確認する開発用ツール |
| `src/tray.rs` | タスクトレイ常駐（`--tray`、Windows のみ） |
| `src/ui_tests.rs` | テスト専用。窓を出さずに画面の操作（ドロップ・キー・ホイール・クリック）を確かめる |
| `docs/office-peek-spec.md` | この仕様書。GitHub ではこのフォルダに置く |
| `.gitignore` | `target/`（ビルド結果）と `dist/`（配布用 zip）を Git に入れない |
| `LICENSE` | MIT ライセンス（著作権者の表記は「reOfficePeak contributors」） |
| `scripts/third_party_licenses.py` | exe に組み込むライブラリのライセンス文を1つにまとめる（配布用） |
| `scripts/make_dist.ps1` | 配布用 zip を `dist\` に作る |

### 5.1 ライブラリ（確認済みの版）

| クレート | 版 | 用途 |
|---|---|---|
| betteroffice-xlsx / betteroffice-pptx | 0.7.1（固定） | 解析と描画。Apache-2.0 |
| eframe | 0.38.1 | 画面 |
| png | 0.18.1 | 描画結果の読み取り |
| zip | 8.6.0 | ファイルの中身の確認、図形用の一時 pptx の作成 |
| roxmltree | 0.21.3 | 図形 XML の解析 |
| ttf-parser | 0.25.1 | フォント名の読み取り |
| memmap2 | 0.9.12 | フォント走査 |
| unicode-normalization | 0.1.26 | フォント名の正規化 |
| chrono | 0.4.46 | TODAY() などに渡す現在時刻 |
| hayro | 0.10.0 | PDF の解析と描画（暗号化した PDF の解除を含む）。MIT OR Apache-2.0。標準14書体の代わりに Foxit のフォント（BSD）を内蔵する |
| xxun-gridcraft-xlsx | 0.7.0（固定） | パスワード付き xlsx / pptx の暗号の解除（`decrypt`）、.xls の読み込みと xlsx への書き出し（`read_xls`、`write_xlsx`）。MIT OR Apache-2.0 |
| xxun-ppt | 0.7.0（固定） | .ppt の読み込み（`import`） |
| xxun-deckcraft-pptx | 0.7.0（固定） | 読み込んだ .ppt を pptx に書き出す（`export`） |
| winresource | 0.1.34 | ビルド時のみ。アイコンと説明を exe に埋め込む |
| png（ビルド時） | 0.18.1 | ビルド時のみ。アイコンの 256px を PNG にする |
| tray-icon | 0.29.0 | Windows のみ。タスクトレイのアイコンとメニュー（`default-features = false`） |
| windows-sys | 0.61.2 | Windows のみ。常駐の二重起動防止とメッセージループ |
| egui_kittest | 0.38.1 | テスト時のみ（`eframe`・`wgpu` 機能）。窓を出さずに App を動かし、画面を描く |

betteroffice は `default-features = false` で `raster` と `fonts` だけを有効にする。フォント集を同梱せず、PC のフォントを使うため。

### 5.2 スレッドと処理の流れ

- 画面スレッドと描画スレッド1本（スタック64MB）に分ける。画面スレッドでは重い処理をしない。
- 要求の優先順位: ファイルを開く → 表示中の画面 → 手が空いたときの描画（サムネイル、次のスライドの先読み）。
- 表示中の画面の要求は最新の1件だけを残し、古いものは捨てる。
- ファイルを開くたびに世代番号を進め、古い世代の結果は無視する。
- 新しい描画が届くまでは、手元の画像をずらすか伸ばして表示する。固定枠のある方向はずらさない。
- 大きなスライド画像は8枚まで保持し、超えたら現在位置から遠いものを捨てる。

### 5.3 単位と上限

- 96px = 1インチ、1px = 9525 EMU。
- 1回の描画は各辺 4096px まで。
- PDF は 1pt = 96/72px。白地に描く（描画結果は乗算済みのアルファだが、白地なのでそのまま RGBA として使える）。
- Excel は見えている範囲だけを描く。
- 数式は保存済みの計算結果を使い、結果がないものだけ計算する。

### 5.4 フォント

- 探す場所: `%WINDIR%\Fonts`、`%LOCALAPPDATA%\Microsoft\Windows\Fonts`、`%LOCALAPPDATA%\Microsoft\FontCache\4\CloudFonts`
- 名前表の ID 1・4・6（PostScript 名。PDF が使う）・16 を全言語分読み、NFKC 正規化・空白除去・小文字化して索引にする。「ＭＳ Ｐゴシック」と「MS Pゴシック」が同じ書体になる。
- 同名の書体が複数あれば、静的フォント → 斜体の一致 → 太さの近さ（標準400、太字700）の順で選ぶ。
- 見つからなければ似た系統で代える。明朝系は Yu Mincho → MS PMincho、ゴシック系は Yu Gothic → Meiryo → MS PGothic。欧文の対応表は `similar` を参照。
- 描画エンジンは TTC の先頭書体しか読めないため、必要な書体を単体フォントに組み立て直して渡す。
- PDF に埋め込まれていないフォント: 標準14書体は hayro 内蔵のものを使う。それ以外は、書体名（部分埋め込みの印「ABCDEF+」と「,Bold」「-Bold」などを外したものも）で PC のフォントを探す。見つからず、文字集合（CIDSystemInfo）の指定がある書体は日本語の書体で代える（明朝 → SERIF_JP、等幅 → MONO_JP、ほか → SANS_JP）。それもなければ hayro の標準書体。代えたものは「表示の注意」に出す。フォントファイルはメモリにマップし、開いた PDF の間は使い回す。

## 6. 描画エンジンの弱点と補正

betteroffice 0.7.1 をそのまま使うと崩れる点と、本アプリでの対処。**作り直しで最も失われやすい部分なので、必ず維持する。**

| 弱点 | 対処 | 実装 |
|---|---|---|
| Excel の図形・テキストボックス・コネクタ・グループを描かない | 図形1個を1枚のスライドに包んで pptx エンジンで描き、シートに重ねる | `SheetShapes` |
| スライドの背景を透明にできない | 白地と黒地で2回描き、差から透明度を逆算する | `sprite` |
| 固定枠をまたぐ結合セルが枠で切れる | エンジンの固定枠を解除し、最大4区画を自前で合成する。スクロール量が0の方向は分割しない | `render_sheet`, `spans` |
| 左上のセルが画面外にある結合セルを描かない | 左上まで含めて描き、余分を切り落とす（1200万画素、1辺16000px まで） | `lead` |
| 左の画面外からはみ出す長文を描かない | 書き出しのセルまで含めて描く（左へ2400px まで） | `spill` |
| 一部の図形をただの四角で描く | 円柱（`flowChartMagneticDisk`）→ `can`、代替処理 → `roundRect`、準備 → `hexagon` に読み替える | `SHAPE_ALIASES` |
| スクロール範囲に図やグラフが入らない | 図面 XML のアンカーから右下端を求める | `SheetShapes::load` |

図形描画の細部:
- 影や矢印のはみ出し用に、周囲へ24pxの余白を付ける。
- 回転した図形は、アンカーの中心に回転前の大きさで置く。
- 図形の既定文字サイズは11pt。1シート2000個まで。
- ブックのテーマ（色・フォント）と画像を一時 pptx に引き継ぐ。一時 pptx はメモリ上だけに作る。

## 7. 表示できないもの・既知の挙動

### 表示できないもの
- 条件付き書式のカラースケール、データバー、アイコンセット（注意に表示する）
- Excel 内の SmartArt、コメント、フォーム部品（注意には出ない）
- アニメーション、画面切り替え、動画、音声
- パスワード付きの `.xls` / `.ppt`（暗号の解除に対応していないため。xlsx / pptx に保存し直せば開ける）
- PowerPoint 95 以前の `.ppt`、Excel 5.0 / 95 の `.xls`
- `.xls` のグラフ・図形など、xlsx への変換で落ちるもの
- PDF の文字の選択・検索、しおり、リンク

### 既知の挙動
- 図形は画像・グラフより必ず手前に描く。元の重なり順と違うことがある。
- 「表示の注意」のフォントの項目は、別のシートやスライドで出たものも残る。
- PC にないフォントを使った資料は、改行位置や文字幅がずれることがある。
- OneDrive の「オンラインのみ」のファイルは、開くときにダウンロードが入る。
- `.xls` / `.ppt` は変換してから表示するので、xlsx / pptx より開くのが遅く、見た目が元と違うことがある。
- PDF に埋め込まれていない日本語フォントは、似た系統の日本語フォントで代えるため、文字幅がずれることがある。

## 8. ビルド

Rust 1.95 以上が必要（確認済みは 1.97.0）。

### 8.1 Windows でビルドする（この Windows PC の PowerShell）

> この手順（MSVC 版）で、ビルド・テスト・起動を確認済み（2026-12-27、Rust 1.100.1、Visual Studio 2022）。配布した exe は 8.2 の方法で作った。
> アイコンの埋め込みに Windows SDK のリソースコンパイラ（`rc.exe`）を使う。C++ Build Tools に含まれる。

1. **実施前の確認**（想定: バージョンが 1.95.0 以上。コマンドがなければ https://rustup.rs から導入し、C++ Build Tools も入れる）
```powershell
cargo --version
```
2. **ビルド**（`Cargo.toml` のあるフォルダーで実行）
```powershell
cargo build --release
```
3. **実施後の確認**（想定: `True`）
```powershell
Test-Path .\target\release\office-peek.exe
```

exe を差し替えるときは、起動中の Office Peek をすべて閉じてから、同じ場所に上書きする。

### 8.2 Linux から Windows 用を作る（ビルド用の Linux 環境）

MinGW-w64（`x86_64-w64-mingw32-gcc`）を使い、対象は `x86_64-pc-windows-gnu`。

1. **実施前の確認**（想定: 両方ともバージョンが表示される）
```bash
cargo --version
x86_64-w64-mingw32-gcc --version
```
2. **ビルド**
```bash
rustup target add x86_64-pc-windows-gnu
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
cargo build --release --bin office-peek --target x86_64-pc-windows-gnu
```
3. **実施後の確認**（想定: exe が表示される）
```bash
ls -l target/x86_64-pc-windows-gnu/release/office-peek.exe
```

`rustup target add` が使えない環境では、Rust 本体と同じ版の標準ライブラリのソースを用意し、`RUSTC_BOOTSTRAP=1` と `-Zbuild-std=std,panic_unwind` を付けてビルドする。配布した exe はこの方法で作った。

アイコンの埋め込みには MinGW-w64 の `x86_64-w64-mingw32-windres` も必要になる（winresource が使う）。アイコン追加後、この方法でのビルドは未確認。

**`panic = "abort"` にはしない。** 壊れたファイルでもアプリを落とさない仕組み（`catch_unwind`）が効かなくなる。

### 8.3 配布用 zip を作る（GitHub の Releases に添付する）

プロジェクトのフォルダで実行する。Python（`py` コマンド）が要る。

```powershell
powershell -ExecutionPolicy Bypass -File scripts\make_dist.ps1
```

- `cargo build --release --locked` のあと、`dist\office-peek-<版>-windows-x64.zip` を作る。
- exe に残るソースの場所からユーザー名を除く（`--remap-path-prefix` で `C:\build` に置き換える）。残っていたら zip を作らずに止まる。
- `make_dist.ps1` は BOM 付き UTF-8 で保存する。BOM がないと Windows PowerShell が日本語を読み違え、コメントの次の行が実行されないことがある。
- 中身は同じ名前のフォルダ1つに、`office-peek.exe`、`README.md`、`LICENSE`、`THIRD-PARTY-LICENSES.txt`。
- `THIRD-PARTY-LICENSES.txt` は `scripts/third_party_licenses.py` が作る。`cargo metadata` で Windows 向けの通常の依存（PDF・旧形式の対応後は 361 クレート、2026-12-28 時点）をたどり、各クレートの LICENSE などのファイルを書き写す。直下のフォルダ（`src` などを除く）にあるライセンスのファイルも書き写す（hayro-font の `assets/LICENSE_FOXIT` など、内蔵フォントのライセンス）。ファイルを含まないクレート（betteroffice、egui など 43 個）は、Apache-2.0 を選べるものは末尾の Apache License 2.0 全文で、MIT だけのもの（i_key_sort、wuff、yrs）は作者名を入れた MIT の文で補う。通信はしない。
- 依存のライセンスは、GPL だけのものを含まない（`Apache-2.0 OR GPL-2.0-only` の1つは Apache-2.0 を選ぶ）。依存を変えたら、この点を確かめ直す。
- 常駐（`--tray`）が動いていると exe を上書きできずビルドが失敗する。先に右クリック →「常駐を終了」で止める。

## 9. 受け入れ確認

### 自動テスト（`cargo test`、想定: 18件成功）
- フォント名の全角・半角が同一視される
- TTC から取り出した書体が正しく読める
- 資料を閉じた後や開き直した後に、前の資料の結果を混ぜない
- PDF の書体名から部分埋め込みの印と太字などの指定を外す
- 列名が正しい（A, Z, AA, ZZ, AAA, XFD）
- 見本のファイル（`crates/office-render/tests/formats.rs`、7件。パスワードは「peek」）
  - .xls: シート「売上」「メモ」が開き、描ける
  - .ppt: 2枚のスライドが開き、描ける
  - パスワード付き xlsx: なし →「パスワードがかかっています」、違う →「パスワードが違います」（どちらも入力欄を出す印付き）、正しい → 開く
  - パスワード付き pptx: 正しいパスワードで開き、描ける
  - パスワード付き .xls: 入力欄を出さず「対応していません」
  - PDF: 2ページ、A4縦（793×1123px）、描ける、倍率0.5で約397×561、3ページ目はエラー
  - パスワード付き PDF: なし・違う → 入力欄、正しい → 開き、四角が指定の色で描かれる
- 画面の操作（`src/ui_tests.rs`、6件）: 窓を出さず、画面も占有しない。試すファイルはテストの中で作る（旧形式・パスワード付き・PDF だけは上の見本を使う）
  - ドラッグ&ドロップ: 重ねている間の幕、開く、置き換え、複数なら最初の1つ、エラーの後でも開ける
  - エラー表示: 壊れたファイル、対象外の複合ファイル、対象外の ZIP、パスワード付きの .xls の文言
  - パスワード: 小さな窓で入力欄が出る（窓は小さいまま）、違うパスワードで聞き直す（入力は空に戻る）、空の Enter は無視、正しいパスワードで開いて窓が広がる、大きな窓で「開く」ボタンでも開ける
  - 旧形式と PDF: .xls のシート名、.ppt のスライド送り、PDF が縦長でページを送れる、パスワード付き PDF
  - Excel: シート2枚＋非表示1枚で、Ctrl+PageUp / PageDown（非表示シートには進まない）、タブのクリック、シートごとの位置の記憶、矢印（縦40・横80）、Home、Ctrl+Home / End、PageDown、＋ボタン、Ctrl+ホイール、Ctrl+0
  - PowerPoint: → ← ↓ ↑ PageDown PageUp Space Backspace Enter Home End、ホイールでのページ送り、F5 → クリックで次へ → Esc、F11、Ctrl+ホイール、Ctrl+0

### 画面なしの操作確認（場面ごとの画面を PNG で見る）
既存のフォルダを `OFFICE_PEEK_SHOTS` に指定して画面の操作テストを動かすと、各場面の画面を GPU で描いて PNG に書き出す。画面には何も出ない。
```powershell
$env:OFFICE_PEEK_SHOTS = "C:\path\to\shots"; cargo test --release --bin office-peek ui_tests
```
想定: `01_idle.png`（待ち受け）、`02_hovering.png`（ドロップ前の幕）、`05_password_compact.png`（小さな窓のパスワード入力欄）、`11_ctrl_pagedown_sheet2.png`（2枚目のシート）、`22_fullscreen.png`（全画面）、`32_pdf.png`（PDF）など19枚ができる。

本物の OS を通す部分（エクスプローラーからの OLE ドロップ、実際のキーボード・マウス）はこのテストでは通らない。そこは配布前に「目視」で確かめる。

### 画面なしの描画確認
```bash
cargo run -p office-render --example render -- 入力ファイル 出力フォルダ [パスワード]
```
想定: シートまたはスライドごとの PNG が、先に作っておいた出力フォルダにできる。

### 目視

| 確認すること | 想定 |
|---|---|
| 待ち受け画面へ xlsx / pptx をドロップ | 開く |
| exe にファイルを渡して起動 | 待ち受け画面を通らずに開く |
| 固定枠をまたぐ表題（結合セル）を横スクロール | 切れたり白く抜けたりしない |
| 方眼紙風のシートを斜めにスクロール | 結合セルと、はみ出した長文が消えない |
| 図形、矢印、吹き出し、グループ、回転した図形のあるシート | 正しい位置に出て、背景が白く抜けない |
| 円柱（DB の図形） | 四角ではなく円柱になる |
| グラフや画像がセル範囲の外にある | そこまでスクロールできる |
| F5 → Esc | 全画面になり、元に戻る |
| 引数なしで起動 | 小さな待ち受けの窓が出る。資料を落とすと大きく広がる |
| `--tray` で起動し、トレイのアイコンを左クリック | 小さな待ち受けの窓が出る。右クリック →「常駐を終了」でアイコンが消える |
| `--tray` で2回起動 | トレイのアイコンは1つだけ |
| 壊れたファイル | 落ちずに理由が出る |
| パスワード付きの xlsx / pptx / PDF | 入力欄が出て、正しいパスワードで開く |
| .xls / .ppt / PDF をドロップ | 開く（PDF はページを送れる） |
| エクスプローラーで exe を見る、起動してタスクバーを見る | Office Peek のアイコンが出る |

### 確認状況
- Linux 上の同じコードで確認済み: 表示、キー操作、拡大、全画面、エラー表示
- この仕様書だけから復元したソースでビルドとテストが通り、サンプルの描画結果が元と一致することを確認済み（2026-12-25、Linux）
- Windows 11 実機（8.1 の方法で作った exe）で確認済み（2026-12-27）:
  - 自動テスト3件、画面なしの描画（図形・円柱・回転・結合セル）
  - エラー表示: 壊れたファイル、旧形式、対象外の ZIP
  - ドラッグ&ドロップ: 待ち受け画面へ、表示中の資料の置き換え、複数ファイルは最初の1つだけ、ドラッグ中の幕
  - Excel: PageDown、Ctrl+End、Ctrl+Home、矢印、Home、Ctrl+0、＋ボタン、Ctrl+ホイール、固定枠をまたぐ結合セルの横スクロール、非表示シートのタブを出さない
  - PowerPoint: → ↑ Space Backspace Home End、F5 → クリックで次へ → Esc、Ctrl+ホイール、拡大中のドラッグ、Ctrl+0、非表示スライドのサムネイル
  - アイコン: exe、窓、タスクバー
- Windows 11 で画面の操作テストにより確認済み（2026-12-27、実機の入力ではない）: Ctrl+PageUp / PageDown、タブのクリック、ホイールでのページ送り、F11
- Windows 11 実機で確認済み（2026-12-27、小さな窓とトレイ追加後）: 引数なしで小さな待ち受けの窓が出る、`--tray` で窓を出さずに常駐、2つ目の `--tray` はすぐ終了。小さな窓で開けなかったときは小さいまま、開けたら 1280×820 に広がることは画面の操作テストで確認
- Windows 11 で確認済み（2026-12-28、パスワード付き・旧形式・PDF の対応後）: 自動テスト18件、画面の操作テストの画面（パスワード入力欄、.xls、.ppt、PDF、パスワード付き PDF）、見本の描画結果（.xls の表、.ppt の箇条書きと図形、PDF の日本語）
- Windows で未確認: トレイのアイコンのクリックとメニュー（実機の操作）、実際の業務資料での見た目、PDF に埋め込まれていない日本語フォントの代替（見本がない）、ページの大きさがまちまちな PDF
- 参考値（Linux）: 5万行×20列の xlsx を約2.3秒で開く。サンプル1つを開いた状態でメモリ約220MB

## 10. 見送った案（未実装）

| 案 | 判断 |
|---|---|
| Esc で窓を閉じる | 次の版の候補 |
| 複数ファイルを別々の窓で開く | 次の版の候補 |
| 窓の大きさと位置を記憶 | 次の版の候補 |
| 引数なしの起動でファイル選択画面を出す | 次の版の候補 |
| 右クリックに「Office Peekで見る」を追加 | 作り直しが続く間は見送り。レジストリ登録が必要なため、「送る」か「プログラムから開く」で代用 |
| エクスプローラーのプレビュー欄に表示 | 見送り。別部品の開発が必要 |

### 補足: 右クリックから開く方法（アプリの変更なし）
- 「プログラムから開く」→「別のプログラムを選択」で exe を指定し、「一度だけ」を選ぶ。
- または「送る」フォルダーに exe のショートカットを置く。Windows 11 では「その他のオプションを確認」の中に出る。
- どちらも exe の場所を参照するので、同じ場所に上書きすれば登録し直さなくてよい。

## 付録A. 全ソース

- `### ファイル:` の後がパス、その直後のコードブロックの中身がファイルの全文。文字コードは UTF-8、改行は LF、末尾に改行1つ。
- `Cargo.lock` は長いため収録していない。間接的に使うライブラリの版まで完全に揃えるときは、`office-peek-source.zip` の `Cargo.lock` を使う。

### ファイル: `Cargo.toml`

````toml
[workspace]
members = [".", "crates/office-render"]
default-members = [".", "crates/office-render"]
resolver = "3"

[package]
name = "office-peek"
version = "0.1.3"
edition = "2024"
description = "xlsx / xls / pptx / ppt / PDF viewer (view only)"
license = "MIT"
publish = false

[dependencies]
# 読み込みと描画。reExplorer のプレビューとも共用する
office-render = { path = "crates/office-render" }
eframe = { version = "0.38.1", default-features = false, features = ["glow", "x11"] }

[dev-dependencies]
png = "0.18"
zip = { version = "8", default-features = false, features = ["deflate"] }
# 窓を出さずに画面の操作と描画を確かめる(src/ui_tests.rs)
egui_kittest = { version = "0.38.1", features = ["eframe", "wgpu"] }

[build-dependencies]
png = "0.18"
winresource = "0.1"

[target.'cfg(windows)'.dependencies]
eframe = { version = "0.38.1", default-features = false, features = ["glow", "wgpu"] }
# タスクトレイ常駐(--tray)
tray-icon = { version = "0.29", default-features = false }
windows-sys = { version = "0.61", features = ["Win32_Foundation", "Win32_Security", "Win32_System_Threading", "Win32_UI_WindowsAndMessaging"] }

[profile.release]
opt-level = 3
lto = "thin"
strip = true
codegen-units = 4

[profile.dev]
opt-level = 2
debug = false
````

### ファイル: `build.rs`

````rust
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
````

### ファイル: `crates/office-render/Cargo.toml`

````toml
[package]
name = "office-render"
version = "0.1.0"
edition = "2024"
description = "xlsx / pptx を画像に描く部品。画面のライブラリには依存しない"
license = "MIT"
publish = false

[features]
# 使う側が選ぶ。外すと、その形式は「対応していません」と返す
default = ["pdf", "legacy"]
# PDF
pdf = ["dep:hayro"]
# パスワード付きの xlsx / pptx と、旧形式の .xls / .ppt
legacy = ["dep:gridcraft-xlsx", "dep:ppt", "dep:deckcraft-pptx"]

[dependencies]
betteroffice-xlsx = { version = "=0.7.1", default-features = false, features = ["raster", "fonts"] }
betteroffice-pptx = { version = "=0.7.1", default-features = false, features = ["raster", "fonts"] }
png = "0.18"
chrono = { version = "0.4", default-features = false, features = ["clock"] }
ttf-parser = "0.25"
memmap2 = "0.9"
unicode-normalization = "0.1"
zip = { version = "8", default-features = false, features = ["deflate"] }
roxmltree = "0.21"
# PDF を描く
hayro = { version = "0.10", optional = true }
# パスワード付きの xlsx / pptx を解く、.xls を xlsx に直す
gridcraft-xlsx = { package = "xxun-gridcraft-xlsx", version = "=0.7.0", optional = true }
# .ppt を pptx に直す
ppt = { package = "xxun-ppt", version = "=0.7.0", optional = true }
deckcraft-pptx = { package = "xxun-deckcraft-pptx", version = "=0.7.0", optional = true }

[[test]]
name = "formats"
required-features = ["pdf", "legacy"]
````

### ファイル: `crates/office-render/src/lib.rs`

````rust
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
````

### ファイル: `src/main.rs`

````rust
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
````

### ファイル: `src/tray.rs`

````rust
//! タスクトレイ常駐。`office-peek.exe --tray` で起動したときだけ動く(オン・オフ式)。
//!
//! トレイのアイコンを左クリックすると、小さな待ち受けの窓を別のプロセスで開く
//! (窓ごとに独立したプロセスという作りは変えない)。右クリックのメニューから終了する。
//! 常駐は1つだけ。設定ファイルやレジストリには何も書かない。

use std::process::Command;

use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, MSG, PostQuitMessage, TranslateMessage,
};

/// トレイのアイコン(32px, RGBA)。build.rs が描く。
const TRAY_ICON: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/icon32.rgba"));

pub fn run() {
    // 2つ目の常駐は起動しない。ミューテックスはプロセスの終了まで持ち続ける
    let name: Vec<u16> = "Local\\OfficePeekTray\0".encode_utf16().collect();
    // SAFETY: 名前は NUL 終端の UTF-16。戻り値のハンドルはプロセス終了時に OS が閉じる
    let _mutex = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    // SAFETY: 直前の API 呼び出しの結果を読むだけ
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return;
    }

    let open = MenuItem::new("待ち受けの窓を開く", true, None);
    let quit = MenuItem::new("常駐を終了", true, None);
    let Ok(menu) = Menu::with_items(&[&open, &PredefinedMenuItem::separator(), &quit]) else {
        return;
    };
    let Ok(icon) = Icon::from_rgba(TRAY_ICON.to_vec(), 32, 32) else {
        return;
    };
    let Ok(_tray) = TrayIconBuilder::new()
        .with_icon(icon)
        .with_tooltip("reOfficePeak(クリックで開く)")
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()
    else {
        return;
    };

    // トレイのアイコンへの操作は、このスレッドのメッセージとして届く
    // SAFETY: MSG はただのデータ構造なので 0 埋めで初期化できる
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    // SAFETY: このスレッドのメッセージを受け取り、配るだけ
    while unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) } > 0 {
        unsafe {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        while let Ok(event) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                launch();
            }
        }
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == *open.id() {
                launch();
            } else if event.id == *quit.id() {
                // SAFETY: このスレッドのメッセージループを終わらせる
                unsafe { PostQuitMessage(0) };
            }
        }
    }
}

/// 待ち受けの窓を、別のプロセスとして開く。
fn launch() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = Command::new(exe).spawn();
    }
}
````

### ファイル: `src/ui_tests.rs`

````rust
//! 窓を出さずに、画面の操作(ドロップ・キー・ホイール・クリック)を確かめる。
//!
//! egui_kittest で本物の `App` を動かし、入力を送って状態を調べる。画面は一切使わない。
//! 環境変数 `OFFICE_PEEK_SHOTS` に既存のフォルダを指定すると、各場面の画面を GPU で
//! 描いて PNG で書き出す(これも画面には出ない)。
//! 試すファイルは、仕様書に全ソースを収められるよう、テストの中でコードから作る。
//! ただし旧形式・パスワード付き・PDF は Office で作った見本を使う
//! (crates/office-render/tests/fixtures、scripts/make_fixtures.ps1 で作り直せる)。

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use eframe::egui::{self, Event, Key, Modifiers, MouseWheelUnit, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use super::{App, View};

// ------------------------------------------------------------ 試すファイル

const H: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PR: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const CT: &str = "application/vnd.openxmlformats-officedocument";

fn write_zip(path: &Path, parts: &[(&str, String)]) {
    let mut zip = zip::ZipWriter::new(File::create(path).unwrap());
    for (name, body) in parts {
        zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
}

/// 表示シート2枚と非表示シート1枚。1枚目は固定枠と、固定枠をまたぐ結合セルの表題。
fn write_book(path: &Path) {
    let columns: Vec<String> = (1..=20).map(super::column_name).collect();
    let cells = |r: u32, label: &str| -> String {
        columns
            .iter()
            .map(|c| format!(r#"<c r="{c}{r}" t="inlineStr"><is><t>{label}{c}{r}</t></is></c>"#))
            .collect()
    };
    let text = |r: &str, t: &str| format!(r#"<c r="{r}" t="inlineStr"><is><t>{t}</t></is></c>"#);
    let sheet = |pane: &str, rows: String, merges: &str| {
        format!(
            r#"{H}<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="{R}"><sheetViews><sheetView workbookViewId="0">{pane}</sheetView></sheetViews><sheetData>{rows}</sheetData>{merges}</worksheet>"#
        )
    };
    let first: String = std::iter::once(format!(r#"<row r="1">{}</row>"#, text("A1", "固定枠をまたぐ表題(結合セル)テスト")))
        .chain((3..=80).map(|r| format!(r#"<row r="{r}">{}</row>"#, cells(r, "一"))))
        .collect();
    let second: String = std::iter::once(format!(r#"<row r="1">{}</row>"#, text("A1", "2枚目のシート")))
        .chain((3..=30).map(|r| format!(r#"<row r="{r}">{}</row>"#, cells(r, "二"))))
        .collect();
    let types: String = (1..=3)
        .map(|n| format!(r#"<Override PartName="/xl/worksheets/sheet{n}.xml" ContentType="{CT}.spreadsheetml.worksheet+xml"/>"#))
        .collect();
    let links: String = (1..=3)
        .map(|n| format!(r#"<Relationship Id="rId{n}" Type="{R}/worksheet" Target="worksheets/sheet{n}.xml"/>"#))
        .collect();
    write_zip(
        path,
        &[
            ("[Content_Types].xml", format!(r#"{H}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="{CT}.spreadsheetml.sheet.main+xml"/>{types}</Types>"#)),
            ("_rels/.rels", format!(r#"{H}<Relationships xmlns="{PR}"><Relationship Id="rId1" Type="{R}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#)),
            ("xl/workbook.xml", format!(r#"{H}<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="{R}"><sheets><sheet name="1枚目" sheetId="1" r:id="rId1"/><sheet name="2枚目" sheetId="2" r:id="rId2"/><sheet name="隠し" sheetId="3" state="hidden" r:id="rId3"/></sheets></workbook>"#)),
            ("xl/_rels/workbook.xml.rels", format!(r#"{H}<Relationships xmlns="{PR}">{links}</Relationships>"#)),
            ("xl/worksheets/sheet1.xml", sheet(r#"<pane xSplit="1" ySplit="2" topLeftCell="B3" activePane="bottomRight" state="frozen"/>"#, first, r#"<mergeCells count="1"><mergeCell ref="A1:F1"/></mergeCells>"#)),
            ("xl/worksheets/sheet2.xml", sheet("", second, "")),
            ("xl/worksheets/sheet3.xml", sheet("", String::new(), "")),
        ],
    );
}

/// 2枚のスライド。2枚目は非表示。
fn write_deck(path: &Path) {
    let ns = format!(r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="{R}" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#);
    let tree = r#"<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>"#;
    let shape = |prst: &str, color: &str, text: &str| {
        format!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="s"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="2438400" y="1371600"/><a:ext cx="7315200" cy="4114800"/></a:xfrm><a:prstGeom prst="{prst}"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="{color}"/></a:solidFill></p:spPr><p:txBody><a:bodyPr anchor="ctr"/><a:p><a:pPr algn="ctr"/><a:r><a:rPr lang="ja-JP" sz="4000"><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill></a:rPr><a:t>{text}</a:t></a:r></a:p></p:txBody></p:sp>"#
        )
    };
    let slide = |hidden: &str, body: String| format!(r#"{H}<p:sld {ns}{hidden}><p:cSld><p:spTree>{tree}{body}</p:spTree></p:cSld></p:sld>"#);
    let layout_rel = format!(r#"{H}<Relationships xmlns="{PR}"><Relationship Id="rId1" Type="{R}/slideLayout" Target="../slideLayouts/slideLayout1.xml"/></Relationships>"#);
    let types: String = (1..=2)
        .map(|n| format!(r#"<Override PartName="/ppt/slides/slide{n}.xml" ContentType="{CT}.presentationml.slide+xml"/>"#))
        .collect();
    write_zip(
        path,
        &[
            ("[Content_Types].xml", format!(r#"{H}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/ppt/presentation.xml" ContentType="{CT}.presentationml.presentation.main+xml"/><Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="{CT}.presentationml.slideMaster+xml"/><Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="{CT}.presentationml.slideLayout+xml"/><Override PartName="/ppt/theme/theme1.xml" ContentType="{CT}.theme+xml"/>{types}</Types>"#)),
            ("_rels/.rels", format!(r#"{H}<Relationships xmlns="{PR}"><Relationship Id="rId1" Type="{R}/officeDocument" Target="ppt/presentation.xml"/></Relationships>"#)),
            ("ppt/presentation.xml", format!(r#"{H}<p:presentation {ns}><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst><p:sldIdLst><p:sldId id="256" r:id="rS1"/><p:sldId id="257" r:id="rS2"/></p:sldIdLst><p:sldSz cx="12192000" cy="6858000"/><p:notesSz cx="6858000" cy="9144000"/></p:presentation>"#)),
            ("ppt/_rels/presentation.xml.rels", format!(r#"{H}<Relationships xmlns="{PR}"><Relationship Id="rId1" Type="{R}/slideMaster" Target="slideMasters/slideMaster1.xml"/><Relationship Id="rId2" Type="{R}/theme" Target="theme/theme1.xml"/><Relationship Id="rS1" Type="{R}/slide" Target="slides/slide1.xml"/><Relationship Id="rS2" Type="{R}/slide" Target="slides/slide2.xml"/></Relationships>"#)),
            ("ppt/theme/theme1.xml", include_str!("../crates/office-render/src/default_theme.xml").to_owned()),
            ("ppt/slideMasters/slideMaster1.xml", format!(r#"{H}<p:sldMaster {ns}><p:cSld><p:spTree>{tree}</p:spTree></p:cSld><p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst></p:sldMaster>"#)),
            ("ppt/slideMasters/_rels/slideMaster1.xml.rels", format!(r#"{H}<Relationships xmlns="{PR}"><Relationship Id="rId1" Type="{R}/slideLayout" Target="../slideLayouts/slideLayout1.xml"/><Relationship Id="rId2" Type="{R}/theme" Target="../theme/theme1.xml"/></Relationships>"#)),
            ("ppt/slideLayouts/slideLayout1.xml", format!(r#"{H}<p:sldLayout {ns} type="blank"><p:cSld><p:spTree>{tree}</p:spTree></p:cSld></p:sldLayout>"#)),
            ("ppt/slideLayouts/_rels/slideLayout1.xml.rels", format!(r#"{H}<Relationships xmlns="{PR}"><Relationship Id="rId1" Type="{R}/slideMaster" Target="../slideMasters/slideMaster1.xml"/></Relationships>"#)),
            ("ppt/slides/slide1.xml", slide("", shape("flowChartMagneticDisk", "4F81BD", "1枚目(円柱)"))),
            ("ppt/slides/_rels/slide1.xml.rels", layout_rel.clone()),
            ("ppt/slides/slide2.xml", slide(r#" show="0""#, shape("ellipse", "C0504D", "2枚目(非表示)"))),
            ("ppt/slides/_rels/slide2.xml.rels", layout_rel),
        ],
    );
}

/// 試すファイルを置いたフォルダ。テストの実行ごとに1回だけ作る。
fn samples() -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("office-peek-ui-tests-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        write_book(&dir.join("book.xlsx"));
        write_deck(&dir.join("deck.pptx"));
        std::fs::write(dir.join("broken.xlsx"), b"not a zip file").unwrap();
        // 旧形式の入れ物の印だけがあり、中身は Excel でも PowerPoint でもない
        let mut legacy = vec![0xD0, 0xCF, 0x11, 0xE0];
        legacy.resize(512, 0);
        std::fs::write(dir.join("legacy.doc"), legacy).unwrap();
        write_zip(&dir.join("other.xlsx"), &[("readme.txt", "zip だが Office ではない".into())]);
        dir
    })
}

fn sample(name: &str) -> PathBuf {
    let made = samples().join(name);
    if made.exists() {
        return made;
    }
    // Office で作った見本。パスワードはすべて「peek」
    Path::new(env!("CARGO_MANIFEST_DIR")).join("crates/office-render/tests/fixtures").join(name)
}

// ------------------------------------------------------------ 動かす道具

#[derive(Debug)]
struct Dropped(PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

fn shots() -> Option<PathBuf> {
    std::env::var_os("OFFICE_PEEK_SHOTS").map(PathBuf::from).filter(|p| p.is_dir())
}

fn start(path: Option<PathBuf>) -> Harness<'static, App> {
    // 実機と同じ大きさ・明るい配色にする(テスト用の土台は既定が暗い配色)
    let size = if path.is_some() { super::FULL_SIZE } else { super::COMPACT_SIZE };
    let mut builder = Harness::builder()
        .with_size(size)
        .with_pixels_per_point(1.0)
        .with_theme(egui::Theme::Light);
    if shots().is_some() {
        builder = builder.wgpu();
    }
    builder.build_eframe(move |cc| App::with_file(cc, path))
}

/// 描画スレッドの結果が画面に届き、表示が落ち着いたか。
fn settled(app: &App) -> bool {
    match &app.view {
        View::Loading => false,
        View::Book(book) => book.image.as_ref().is_some_and(|i| Some(i.view) == book.asked),
        View::Deck(deck) => {
            deck.thumbs.len() == deck.slides.len()
                && deck.asked.is_some_and(|(index, scale)| deck.large.get(&index).is_some_and(|s| s.scale == scale))
        }
        View::Empty | View::Failed(_) | View::Locked(_) => true,
    }
}

/// 送った入力を処理し、表示が落ち着くまで進める。
fn settle(h: &mut Harness<'_, App>) {
    let start = Instant::now();
    loop {
        h.step();
        if settled(h.state()) {
            h.step();
            if settled(h.state()) {
                return;
            }
        }
        assert!(start.elapsed() < Duration::from_secs(60), "表示が落ち着きません");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn shot(h: &mut Harness<'_, App>, name: &str) {
    let Some(dir) = shots() else {
        return;
    };
    let image = h.render().expect("画面を描けません");
    let file = File::create(dir.join(format!("{name}.png"))).unwrap();
    let mut encoder = png::Encoder::new(file, image.width(), image.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder.write_header().unwrap().write_image_data(image.as_raw()).unwrap();
}

fn drop_files(h: &mut Harness<'_, App>, names: &[&str]) {
    h.input_mut().dropped_files = names
        .iter()
        .map(|n| Arc::new(Dropped(sample(n))) as egui::DroppedFileHandle)
        .collect();
    settle(h);
}

fn press(h: &mut Harness<'_, App>, key: Key) {
    h.key_press(key);
    settle(h);
}

fn press_ctrl(h: &mut Harness<'_, App>, key: Key) {
    h.key_press_modifiers(Modifiers::COMMAND, key);
    settle(h);
}

/// Ctrl+ホイール。`delta` が正なら拡大。
fn ctrl_wheel(h: &mut Harness<'_, App>, at: Pos2, delta: f32) {
    h.hover_at(at);
    let wheel = Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, delta),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::COMMAND,
    };
    h.event_modifiers(wheel, Modifiers::COMMAND);
    settle(h);
}

fn wheel(h: &mut Harness<'_, App>, at: Pos2, delta: f32) {
    h.hover_at(at);
    h.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, delta),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    settle(h);
}

fn click(h: &mut Harness<'_, App>, at: Pos2) {
    h.hover_at(at);
    h.drag_at(at);
    h.drop_at(at);
    settle(h);
}

fn book<'h>(h: &'h Harness<'_, App>) -> &'h super::Book {
    match &h.state().view {
        View::Book(book) => book,
        _ => panic!("Excel を表示していません"),
    }
}

fn deck<'h>(h: &'h Harness<'_, App>) -> &'h super::Deck {
    match &h.state().view {
        View::Deck(deck) => deck,
        _ => panic!("PowerPoint を表示していません"),
    }
}

fn locked<'h>(h: &'h Harness<'_, App>) -> &'h super::Locked {
    match &h.state().view {
        View::Locked(locked) => locked,
        _ => panic!("パスワードの入力欄を出していません"),
    }
}

/// 入力欄にパスワードを打って Enter を押す。
fn enter_password(h: &mut Harness<'_, App>, password: &str) {
    h.event(Event::Text(password.into()));
    h.step();
    press(h, Key::Enter);
}

fn failed<'h>(h: &'h Harness<'_, App>) -> &'h str {
    match &h.state().view {
        View::Failed(message) => message,
        _ => panic!("エラー表示ではありません"),
    }
}

// ------------------------------------------------------------ テスト

fn window_size(h: &Harness<'_, App>) -> egui::Vec2 {
    h.ctx.viewport_rect().size()
}

/// 直前の画面でアプリが指定した窓のタイトル。
fn window_title(h: &Harness<'_, App>) -> Option<String> {
    h.output().viewport_output.get(&egui::ViewportId::ROOT)?.commands.iter().rev().find_map(|c| match c {
        egui::ViewportCommand::Title(title) => Some(title.clone()),
        _ => None,
    })
}

#[test]
fn drag_and_drop() {
    let mut h = start(None);
    settle(&mut h);
    assert!(matches!(h.state().view, View::Empty));
    assert_eq!(window_size(&h), super::COMPACT_SIZE);
    assert_eq!(window_title(&h).as_deref(), Some("reOfficePeak"));
    shot(&mut h, "01_idle");

    // 重ねている間は幕を出す
    h.input_mut().hovered_files = vec![egui::HoveredFile { path: Some(sample("book.xlsx")), ..Default::default() }];
    settle(&mut h);
    shot(&mut h, "02_hovering");
    h.input_mut().hovered_files.clear();

    // 開けなかったときは小さな窓のまま
    drop_files(&mut h, &["broken.xlsx"]);
    assert_eq!(window_size(&h), super::COMPACT_SIZE);
    shot(&mut h, "03_error_compact");

    // 開いたら大きな窓に広げる
    drop_files(&mut h, &["book.xlsx"]);
    assert_eq!(book(&h).sheets.len(), 3);
    assert_eq!(h.state().title, "book.xlsx");
    assert_eq!(window_size(&h), super::FULL_SIZE);
    assert!(!h.state().compact);
    assert_eq!(window_title(&h).as_deref(), Some("book.xlsx - reOfficePeak"));

    // 表示中の資料を置き換える
    drop_files(&mut h, &["deck.pptx"]);
    assert_eq!(deck(&h).slides.len(), 2);

    // 複数なら最初の1つだけ
    drop_files(&mut h, &["broken.xlsx", "book.xlsx"]);
    assert_eq!(failed(&h), "Excel / PowerPoint / PDF のファイルではないか、壊れています");
    assert_eq!(h.state().title, "broken.xlsx");

    // エラーの後でも開ける
    drop_files(&mut h, &["book.xlsx"]);
    assert_eq!(book(&h).active, 0);
}

#[test]
fn error_messages() {
    for (name, expected) in [
        ("broken.xlsx", "Excel / PowerPoint / PDF のファイルではないか、壊れています"),
        ("legacy.doc", "Excel / PowerPoint / PDF のファイルではないか、壊れています"),
        ("other.xlsx", "対応しているのは Excel(.xlsx / .xls)、PowerPoint(.pptx / .ppt)、PDF です"),
    ] {
        let mut h = start(Some(sample(name)));
        settle(&mut h);
        assert_eq!(failed(&h), expected, "{name}");
    }
    let mut h = start(Some(sample("locked.xls")));
    settle(&mut h);
    assert!(failed(&h).starts_with("パスワード付きの旧形式 Excel(.xls)には対応していません"));
    shot(&mut h, "04_error_locked_xls");
}

#[test]
fn passwords() {
    // 待ち受けの小さな窓にパスワード付きのファイルを落とす
    let mut h = start(None);
    settle(&mut h);
    drop_files(&mut h, &["locked.xlsx"]);
    assert_eq!(locked(&h).reason, "パスワードがかかっています");
    assert_eq!(window_size(&h), super::COMPACT_SIZE);
    shot(&mut h, "05_password_compact");

    // 違うパスワードなら、もう一度聞く(打った文字は残さない)
    enter_password(&mut h, "nope");
    assert_eq!(locked(&h).reason, "パスワードが違います");
    assert!(locked(&h).password.is_empty());
    shot(&mut h, "06_password_wrong");

    // 空のまま Enter では何もしない
    press(&mut h, Key::Enter);
    assert_eq!(locked(&h).reason, "パスワードが違います");

    // 正しいパスワードで開き、窓を広げる
    enter_password(&mut h, "peek");
    assert_eq!(book(&h).sheets.len(), 2);
    assert_eq!(window_size(&h), super::FULL_SIZE);

    // 大きな窓では「開く」ボタンでも開ける
    drop_files(&mut h, &["locked.pptx"]);
    assert_eq!(locked(&h).reason, "パスワードがかかっています");
    shot(&mut h, "07_password_full");
    h.event(Event::Text("peek".into()));
    h.step();
    h.get_by_label("開く").click();
    settle(&mut h);
    assert_eq!(deck(&h).slides.len(), 2);
}

#[test]
fn legacy_files_and_pdf() {
    let mut h = start(Some(sample("book.xls")));
    settle(&mut h);
    let names: Vec<_> = book(&h).sheets.iter().map(|s| s.name.clone()).collect();
    assert_eq!(names, ["売上", "メモ"]);
    shot(&mut h, "30_xls");

    drop_files(&mut h, &["deck.ppt"]);
    assert_eq!(deck(&h).slides.len(), 2);
    press(&mut h, Key::ArrowRight);
    assert_eq!(deck(&h).index, 1);
    shot(&mut h, "31_ppt");

    // PDF はページをスライドのように送る。A4縦
    drop_files(&mut h, &["doc.pdf"]);
    let size = deck(&h).size;
    assert!(size.y > size.x * 1.4, "{size:?}");
    assert_eq!(deck(&h).slides.len(), 2);
    shot(&mut h, "32_pdf");
    press(&mut h, Key::End);
    assert_eq!(deck(&h).index, 1);
    assert!(deck(&h).odd_sizes.is_empty());

    drop_files(&mut h, &["locked.pdf"]);
    enter_password(&mut h, "peek");
    assert_eq!(deck(&h).slides.len(), 1);
    shot(&mut h, "33_locked_pdf");
}

#[test]
fn excel_sheets_and_keys() {
    let mut h = start(Some(sample("book.xlsx")));
    settle(&mut h);
    let names: Vec<_> = book(&h).sheets.iter().map(|s| s.name.clone()).collect();
    // 非表示シートは空名にしてタブに出さない
    assert_eq!(names, ["1枚目", "2枚目", ""]);
    assert!(h.query_by_label("隠し").is_none());
    shot(&mut h, "10_sheet1");

    // シートごとに位置を覚える
    press(&mut h, Key::PageDown);
    let page = book(&h).scroll[0].y;
    assert!(page > 0.0);

    press_ctrl(&mut h, Key::PageDown);
    assert_eq!(book(&h).active, 1);
    assert_eq!(book(&h).scroll[1], egui::Vec2::ZERO);
    shot(&mut h, "11_ctrl_pagedown_sheet2");

    // 最後の表示シート。非表示シートには進まない
    press_ctrl(&mut h, Key::PageDown);
    assert_eq!(book(&h).active, 1);

    press_ctrl(&mut h, Key::PageUp);
    assert_eq!(book(&h).active, 0);
    assert_eq!(book(&h).scroll[0].y, page);
    press_ctrl(&mut h, Key::PageUp);
    assert_eq!(book(&h).active, 0);

    // タブのクリックでも切り替わる
    h.get_by_label("2枚目").click();
    settle(&mut h);
    assert_eq!(book(&h).active, 1);
    h.get_by_label("1枚目").click();
    settle(&mut h);
    assert_eq!(book(&h).active, 0);

    // 矢印は縦40・横80
    press(&mut h, Key::ArrowDown);
    assert_eq!(book(&h).scroll[0].y, page + 40.0);
    press(&mut h, Key::ArrowRight);
    assert_eq!(book(&h).scroll[0].x, 80.0);
    shot(&mut h, "12_scrolled_frozen");
    press(&mut h, Key::Home);
    assert_eq!(book(&h).scroll[0].x, 0.0);

    press_ctrl(&mut h, Key::End);
    let end = book(&h).scroll[0];
    assert!(end.x > 0.0 && end.y > page);
    press_ctrl(&mut h, Key::Home);
    assert_eq!(book(&h).scroll[0], egui::Vec2::ZERO);

    // ＋ボタン、Ctrl+ホイール、Ctrl+0
    h.get_by_label("＋").click();
    settle(&mut h);
    assert_eq!(book(&h).zoom, 1.25);
    ctrl_wheel(&mut h, pos2(600.0, 400.0), 200.0);
    let zoomed = book(&h).zoom;
    assert!(zoomed > 1.25 && zoomed <= 3.0, "Ctrl+ホイールで拡大しません: {zoomed}");
    shot(&mut h, "13_zoomed");
    press_ctrl(&mut h, Key::Num0);
    assert_eq!(book(&h).zoom, 1.0);
}

#[test]
fn powerpoint_keys() {
    let mut h = start(Some(sample("deck.pptx")));
    settle(&mut h);
    assert!(deck(&h).slides[1].hidden);
    assert_eq!(deck(&h).zoom, None);
    shot(&mut h, "20_deck");

    for (key, index) in [
        (Key::ArrowRight, 1),
        (Key::ArrowLeft, 0),
        (Key::ArrowDown, 1),
        (Key::ArrowUp, 0),
        (Key::PageDown, 1),
        (Key::PageUp, 0),
        (Key::Space, 1),
        (Key::Backspace, 0),
        (Key::Enter, 1),
        (Key::Home, 0),
        (Key::End, 1),
    ] {
        press(&mut h, key);
        assert_eq!(deck(&h).index, index, "{key:?}");
    }
    shot(&mut h, "21_hidden_slide");
    press(&mut h, Key::Home);

    // 収まっているときはホイールでページ送り
    wheel(&mut h, pos2(700.0, 400.0), -120.0);
    assert_eq!(deck(&h).index, 1);
    wheel(&mut h, pos2(700.0, 400.0), 120.0);
    assert_eq!(deck(&h).index, 0);

    // 全画面: F5 → クリックで次へ → Esc
    press(&mut h, Key::F5);
    assert!(deck(&h).full);
    shot(&mut h, "22_fullscreen");
    click(&mut h, pos2(640.0, 410.0));
    assert_eq!(deck(&h).index, 1);
    press(&mut h, Key::Escape);
    assert!(!deck(&h).full);
    press(&mut h, Key::Escape);
    assert!(!deck(&h).full);
    press(&mut h, Key::F11);
    assert!(deck(&h).full);
    press(&mut h, Key::F11);
    assert!(!deck(&h).full);

    // Ctrl+ホイールで拡大、Ctrl+0 で画面に合わせる
    ctrl_wheel(&mut h, pos2(700.0, 400.0), 200.0);
    assert!(deck(&h).zoom.is_some(), "Ctrl+ホイールで拡大しません");
    shot(&mut h, "23_zoomed");
    press_ctrl(&mut h, Key::Num0);
    assert_eq!(deck(&h).zoom, None);
}
````

### ファイル: `crates/office-render/src/engine.rs`

````rust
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
````

### ファイル: `crates/office-render/src/drawings.rs`

````rust
//! Excelシート上の図形・テキストボックスを描くための補助。
//!
//! 表の描画エンジンは画像とグラフしか描かない。一方、図形の中身(DrawingML)は
//! PowerPointと共通なので、図形1個を「1枚のスライド」に包んでpptxエンジンに
//! 描かせ、透明背景の画像としてシートに重ねる。

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read, Write};

use betteroffice_pptx as pptx;
use roxmltree::{Document, Node};

const R_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const P_NS: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const A_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const XDR_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing";
const EMU: f64 = 9525.0;
/// 影・太線・矢印が枠からはみ出す分の余白(px)。
const MARGIN: f64 = 24.0;
const MAX_SHAPES: usize = 2000;

pub type Archive<'a> = zip::ZipArchive<Cursor<&'a [u8]>>;

/// セル(列, 行)とその中のずれ(px)。
#[derive(Clone, Copy, Debug)]
pub struct Corner {
    pub col: u32,
    pub row: u32,
    pub dx: f64,
    pub dy: f64,
}

#[derive(Clone, Copy, Debug)]
enum Anchor {
    Two(Corner, Corner),
    One(Corner, f64, f64),
    Absolute(f64, f64, f64, f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Anchor {
    fn rect(&self, at: &dyn Fn(Corner) -> (f64, f64)) -> Rect {
        match *self {
            Anchor::Two(from, to) => {
                let ((x, y), (x2, y2)) = (at(from), at(to));
                Rect { x, y, w: (x2 - x).max(0.0), h: (y2 - y).max(0.0) }
            }
            Anchor::One(from, w, h) => {
                let (x, y) = at(from);
                Rect { x, y, w, h }
            }
            Anchor::Absolute(x, y, w, h) => Rect { x, y, w, h },
        }
    }
}

struct Shape {
    rect: Rect,
    slide: usize,
}

/// 1シート分の図形。
#[derive(Default)]
pub struct SheetShapes {
    shapes: Vec<Shape>,
    deck: Option<pptx::Presentation>,
    /// 画像・グラフも含めた、描画物の右下端(シートpx)。スクロール範囲に使う。
    pub extent: (f64, f64),
    cache: RefCell<HashMap<(usize, u32), Option<Sprite>>>,
}

struct Sprite {
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

/// ブック全体の部品の場所。
pub struct Parts {
    /// シートの並び順に (名前, 非表示か, 図面パーツ)
    pub sheets: Vec<(bool, Option<String>)>,
}

fn read_text(archive: &mut Archive, path: &str) -> Option<String> {
    let mut bytes = Vec::new();
    archive.by_name(path).ok()?.take(64 << 20).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8(bytes).ok()?;
    Some(text.strip_prefix('\u{feff}').map(str::to_owned).unwrap_or(text))
}

/// `base` から見た相対パスをパッケージ内の絶対パスにする。
fn resolve(base: &str, target: &str) -> String {
    if let Some(absolute) = target.strip_prefix('/') {
        return absolute.to_owned();
    }
    let mut parts: Vec<&str> = base.split('/').collect();
    parts.pop();
    for part in target.split('/') {
        match part {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            part => parts.push(part),
        }
    }
    parts.join("/")
}

struct Rel {
    id: String,
    kind: String,
    target: String,
    external: bool,
}

fn rels(archive: &mut Archive, part: &str) -> Vec<Rel> {
    let (dir, file) = part.rsplit_once('/').unwrap_or(("", part));
    let Some(xml) = read_text(archive, &format!("{dir}/_rels/{file}.rels")) else {
        return Vec::new();
    };
    let Ok(doc) = Document::parse(&xml) else {
        return Vec::new();
    };
    doc.root_element()
        .children()
        .filter_map(|n| {
            let external = n.attribute("TargetMode") == Some("External");
            let target = n.attribute("Target")?;
            Some(Rel {
                id: n.attribute("Id")?.to_owned(),
                kind: n.attribute("Type")?.rsplit('/').next()?.to_owned(),
                target: if external { target.to_owned() } else { resolve(part, target) },
                external,
            })
        })
        .collect()
}

impl Parts {
    pub fn read(archive: &mut Archive) -> Self {
        let workbook = "xl/workbook.xml";
        let links = rels(archive, workbook);
        let mut sheets = Vec::new();
        let xml = read_text(archive, workbook).unwrap_or_default();
        if let Ok(doc) = Document::parse(&xml) {
            for node in doc.descendants().filter(|n| n.tag_name().name() == "sheet") {
                let hidden = matches!(node.attribute("state"), Some("hidden" | "veryHidden"));
                let drawing = node
                    .attributes()
                    .find(|a| a.name() == "id")
                    .and_then(|a| links.iter().find(|l| l.id == a.value()))
                    .and_then(|sheet| {
                        rels(archive, &sheet.target).into_iter().find(|l| l.kind == "drawing")
                    })
                    .map(|l| l.target);
                sheets.push((hidden, drawing));
            }
        }
        Self { sheets }
    }
}

fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    node.children().find(|n| n.tag_name().name() == name)
}

fn number(node: Node, name: &str) -> f64 {
    child(node, name).and_then(|n| n.text()).and_then(|t| t.trim().parse().ok()).unwrap_or(0.0)
}

fn attr(node: Node, name: &str) -> f64 {
    node.attribute(name).and_then(|v| v.parse().ok()).unwrap_or(0.0)
}

fn corner(node: Node) -> Corner {
    Corner {
        col: number(node, "col") as u32,
        row: number(node, "row") as u32,
        dx: number(node, "colOff") / EMU,
        dy: number(node, "rowOff") / EMU,
    }
}

fn anchor(node: Node) -> Option<Anchor> {
    let size = |n: Node| (attr(n, "cx") / EMU, attr(n, "cy") / EMU);
    match node.tag_name().name() {
        "twoCellAnchor" => {
            Some(Anchor::Two(corner(child(node, "from")?), corner(child(node, "to")?)))
        }
        "oneCellAnchor" => {
            let (w, h) = size(child(node, "ext")?);
            Some(Anchor::One(corner(child(node, "from")?), w, h))
        }
        "absoluteAnchor" => {
            let (pos, (w, h)) = (child(node, "pos")?, size(child(node, "ext")?));
            Some(Anchor::Absolute(attr(pos, "x") / EMU, attr(pos, "y") / EMU, w, h))
        }
        _ => None,
    }
}

impl SheetShapes {
    /// `at` はセルの角をシートpxに直す関数。
    pub fn load(archive: &mut Archive, part: &str, at: &dyn Fn(Corner) -> (f64, f64)) -> Self {
        let mut out = Self::default();
        let Some(xml) = read_text(archive, part) else {
            return out;
        };
        let Ok(doc) = Document::parse(&xml) else {
            return out;
        };
        let root = doc.root_element();
        let mut slides = Vec::new();
        for node in root.children() {
            let Some(anchor) = anchor(node) else {
                continue;
            };
            let rect = anchor.rect(at);
            out.extent.0 = out.extent.0.max(rect.x + rect.w);
            out.extent.1 = out.extent.1.max(rect.y + rect.h);
            let Some(shape) = node
                .children()
                .find(|n| matches!(n.tag_name().name(), "sp" | "cxnSp" | "grpSp"))
            else {
                continue;
            };
            let hidden = shape
                .descendants()
                .find(|n| n.tag_name().name() == "cNvPr")
                .is_some_and(|n| matches!(n.attribute("hidden"), Some("1" | "true")));
            if hidden || out.shapes.len() >= MAX_SHAPES {
                continue;
            }
            if let Some((xml, rect)) = slide_xml(&xml, root, shape, rect) {
                out.shapes.push(Shape { rect, slide: slides.len() });
                // 白地と黒地の2枚を作り、差から透明度を求める(`sprite`)。
                slides.push(xml.replacen("@PAPER@", "FFFFFF", 1));
                slides.push(xml.replacen("@PAPER@", "000000", 1));
            }
        }
        if !slides.is_empty() {
            let links = rels(archive, part);
            out.deck = build_deck(archive, &slides, &links)
                .and_then(|bytes| pptx::Presentation::open(&bytes).ok());
        }
        out
    }

    pub fn is_missing(&self) -> bool {
        !self.shapes.is_empty() && self.deck.is_none()
    }

    /// シートの `(x, y)` を左上とする `canvas` の、縦横 `area`(px: x0,y0,x1,y1)に重ねる。
    pub fn paint(
        &self,
        canvas: &mut [u8],
        stride: usize,
        area: (usize, usize, usize, usize),
        origin: (f64, f64),
        scale: f32,
    ) {
        let Some(deck) = &self.deck else {
            return;
        };
        let (x0, y0, x1, y1) = area;
        let s = f64::from(scale);
        let mut cache = self.cache.borrow_mut();
        // 倍率が変わったら古い倍率の画像は捨てる
        cache.retain(|(_, key), _| *key == scale.to_bits());
        for shape in &self.shapes {
            let left = (x0 as f64 + (shape.rect.x - origin.0) * s).round() as i64;
            let top = (y0 as f64 + (shape.rect.y - origin.1) * s).round() as i64;
            let right = left + (shape.rect.w * s).ceil() as i64;
            let bottom = top + (shape.rect.h * s).ceil() as i64;
            if right <= x0 as i64 || bottom <= y0 as i64 || left >= x1 as i64 || top >= y1 as i64 {
                continue;
            }
            let sprite = cache
                .entry((shape.slide, scale.to_bits()))
                .or_insert_with(|| sprite(deck, shape, scale));
            if let Some(sprite) = sprite {
                blend(canvas, stride, area, sprite, left, top);
            }
        }
    }
}

/// エンジンは必ず不透明な紙の上に描くので、白地と黒地の描画結果を比べて
/// 透明度を逆算する。スライドの大きさは全図形で共通なので、図形の部分だけを
/// 切り出して持つ。
fn sprite(deck: &pptx::Presentation, shape: &Shape, scale: f32) -> Option<Sprite> {
    let model = deck.model();
    let side = model.width_emu.max(model.height_emu) as f64 / EMU;
    if side * f64::from(scale) > 8000.0 {
        return None;
    }
    let options = pptx::RenderOptions { scale, ..Default::default() };
    let draw = |slide| {
        let png = deck.render_png(pptx::PngTarget { slide }, &options).ok()?;
        crate::engine::decode(&png.bytes).ok()
    };
    let (white, black) = (draw(shape.slide)?, draw(shape.slide + 1)?);
    let size = |v: f64, max: usize| ((v * f64::from(scale)).ceil() as usize).min(max);
    let width = size(shape.rect.w, white.width);
    let height = size(shape.rect.h, white.height);
    let mut rgba = Vec::with_capacity(width * height * 4);
    for row in 0..height {
        let line = row * white.width * 4..(row * white.width + width) * 4;
        let pairs = white.rgba[line.clone()].chunks_exact(4).zip(black.rgba[line].chunks_exact(4));
        for (w, b) in pairs {
            let gap = (0..3).map(|c| u32::from(w[c].saturating_sub(b[c]))).sum::<u32>() / 3;
            let alpha = 255 - gap.min(255);
            for c in 0..3 {
                rgba.push((u32::from(b[c]) * 255).checked_div(alpha).unwrap_or(0).min(255) as u8);
            }
            rgba.push(alpha as u8);
        }
    }
    Some(Sprite { width, height, rgba })
}

fn blend(
    canvas: &mut [u8],
    stride: usize,
    (x0, y0, x1, y1): (usize, usize, usize, usize),
    sprite: &Sprite,
    left: i64,
    top: i64,
) {
    for sy in 0..sprite.height {
        let y = top + sy as i64;
        if y < y0 as i64 || y >= y1 as i64 {
            continue;
        }
        for sx in 0..sprite.width {
            let x = left + sx as i64;
            if x < x0 as i64 || x >= x1 as i64 {
                continue;
            }
            let from = &sprite.rgba[(sy * sprite.width + sx) * 4..][..4];
            let alpha = u32::from(from[3]);
            if alpha == 0 {
                continue;
            }
            let to = &mut canvas[(y as usize * stride + x as usize) * 4..][..4];
            for c in 0..3 {
                to[c] = ((u32::from(from[c]) * alpha + u32::from(to[c]) * (255 - alpha) + 127) / 255) as u8;
            }
        }
    }
}

/// エンジンがただの四角で描いてしまう図形を、見た目の近い対応済みの図形に読み替える。
const SHAPE_ALIASES: [(&str, &str); 3] = [
    ("prst=\"flowChartMagneticDisk\"", "prst=\"can\""),
    ("prst=\"flowChartAlternateProcess\"", "prst=\"roundRect\""),
    ("prst=\"flowChartPreparation\"", "prst=\"hexagon\""),
];

fn familiar_shapes(xml: &str) -> String {
    SHAPE_ALIASES.iter().fold(xml.to_owned(), |xml, (from, to)| xml.replace(from, to))
}

/// pptxの中に読み替えの必要な図形があれば、読み替えたコピーを返す(元ファイルは変えない)。
pub fn familiar_deck(archive: &mut Archive) -> Option<Vec<u8>> {
    let names: Vec<String> = archive.file_names().map(str::to_owned).collect();
    let mut changed = HashMap::new();
    for name in names.iter().filter(|n| n.starts_with("ppt/slide") && n.ends_with(".xml")) {
        let Some(xml) = read_text(archive, name) else {
            continue;
        };
        if SHAPE_ALIASES.iter().any(|(from, _)| xml.contains(from)) {
            changed.insert(name.clone(), familiar_shapes(&xml));
        }
    }
    if changed.is_empty() {
        return None;
    }
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Stored);
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let file = archive.by_index_raw(index).ok()?;
        if let Some(xml) = changed.get(file.name()) {
            out.start_file(file.name(), options).ok()?;
            out.write_all(xml.as_bytes()).ok()?;
        } else {
            out.raw_copy_file(file).ok()?;
        }
    }
    Some(out.finish().ok()?.into_inner())
}

/// 図形をスライド左上(余白の内側)へ移したスライドXMLと、余白込みのシート上の範囲。
fn slide_xml(source: &str, root: Node, shape: Node, rect: Rect) -> Option<(String, Rect)> {
    let properties = shape
        .children()
        .find(|n| matches!(n.tag_name().name(), "spPr" | "grpSpPr"))?;
    let xfrm = child(properties, "xfrm")?;
    let (off, ext) = (child(xfrm, "off")?, child(xfrm, "ext")?);
    // 回転した図形は、アンカーの枠ではなく回転前の大きさを中心に合わせて置く。
    let (w, h) = if attr(xfrm, "rot") != 0.0 {
        (attr(ext, "cx") / EMU, attr(ext, "cy") / EMU)
    } else {
        (rect.w, rect.h)
    };
    let reach = if attr(xfrm, "rot") != 0.0 { w.hypot(h) } else { 0.0 };
    let outer = Rect {
        x: rect.x + rect.w / 2.0 - w.max(reach) / 2.0 - MARGIN,
        y: rect.y + rect.h / 2.0 - h.max(reach) / 2.0 - MARGIN,
        w: w.max(reach) + MARGIN * 2.0,
        h: h.max(reach) + MARGIN * 2.0,
    };
    let emu = |v: f64| (v * EMU).round() as i64;
    let new_off = format!(
        r#"<a:off xmlns:a="{A_NS}" x="{}" y="{}"/>"#,
        emu((outer.w - w) / 2.0),
        emu((outer.h - h) / 2.0)
    );
    let new_ext = format!(r#"<a:ext xmlns:a="{A_NS}" cx="{}" cy="{}"/>"#, emu(w), emu(h));
    let range = shape.range();
    let mut body = String::with_capacity(range.len() + 256);
    body.push_str(&source[range.start..off.range().start]);
    body.push_str(&new_off);
    body.push_str(&source[off.range().end..ext.range().start]);
    body.push_str(&new_ext);
    body.push_str(&source[ext.range().end..range.end]);

    // 図形の要素名はExcelとPowerPointで同じなので、名前空間だけを読み替える。
    let mut declared = HashSet::new();
    let mut xmlns = String::new();
    for ns in shape.namespaces().chain(root.namespaces()) {
        let Some(name) = ns.name() else {
            continue;
        };
        if name != "xml" && declared.insert(name.to_owned()) {
            let uri = if ns.uri() == XDR_NS { P_NS } else { ns.uri() };
            xmlns.push_str(&format!(r#" xmlns:{name}="{uri}""#));
        }
    }
    let body = familiar_shapes(&body.replace(XDR_NS, P_NS));
    Some((
        format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><q:sld xmlns:q="{P_NS}"{xmlns}><q:cSld><q:bg><q:bgPr><a:solidFill xmlns:a="{A_NS}"><a:srgbClr val="@PAPER@"/></a:solidFill><a:effectLst xmlns:a="{A_NS}"/></q:bgPr></q:bg><q:spTree><q:nvGrpSpPr><q:cNvPr id="1" name=""/><q:cNvGrpSpPr/><q:nvPr/></q:nvGrpSpPr><q:grpSpPr/>{body}</q:spTree></q:cSld></q:sld>"#
        ),
        outer,
    ))
}

const SMALLEST_DECK_SIDE: f64 = 96.0;

fn build_deck(archive: &mut Archive, slides: &[String], links: &[Rel]) -> Option<Vec<u8>> {
    // 全図形が収まる共通のスライド寸法を、各スライドのext最大値から決める。
    let mut width = SMALLEST_DECK_SIDE;
    let mut height = SMALLEST_DECK_SIDE;
    for slide in slides {
        let doc = Document::parse(slide).ok()?;
        let xfrm = doc.descendants().find(|n| n.tag_name().name() == "xfrm")?;
        let (off, ext) = (child(xfrm, "off")?, child(xfrm, "ext")?);
        width = width.max((attr(off, "x") * 2.0 + attr(ext, "cx")) / EMU);
        height = height.max((attr(off, "y") * 2.0 + attr(ext, "cy")) / EMU);
    }
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Stored);
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut put = |name: &str, bytes: &[u8]| -> Option<()> {
        out.start_file(name, options).ok()?;
        out.write_all(bytes).ok()
    };
    let head = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
    let rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let rels_open = format!(
        r#"{head}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#
    );
    let ns = format!(r#"xmlns:a="{A_NS}" xmlns:r="{R_NS}" xmlns:p="{P_NS}""#);
    let ct = "application/vnd.openxmlformats-officedocument";
    let mut types = format!(
        r#"{head}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Default Extension="jpeg" ContentType="image/jpeg"/><Default Extension="jpg" ContentType="image/jpeg"/><Default Extension="gif" ContentType="image/gif"/><Default Extension="emf" ContentType="image/x-emf"/><Default Extension="wmf" ContentType="image/x-wmf"/><Default Extension="svg" ContentType="image/svg+xml"/><Override PartName="/ppt/presentation.xml" ContentType="{ct}.presentationml.presentation.main+xml"/><Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="{ct}.presentationml.slideMaster+xml"/><Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="{ct}.presentationml.slideLayout+xml"/><Override PartName="/ppt/theme/theme1.xml" ContentType="{ct}.theme+xml"/>"#
    );
    let mut ids = String::new();
    let mut deck_rels = format!(
        r#"{rels_open}<Relationship Id="rId1" Type="{rel}/slideMaster" Target="slideMasters/slideMaster1.xml"/><Relationship Id="rId2" Type="{rel}/theme" Target="theme/theme1.xml"/>"#
    );
    let mut slide_rels = format!(
        r#"{rels_open}<Relationship Id="rLayout" Type="{rel}/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>"#
    );
    let mut media = HashSet::new();
    for link in links.iter().filter(|l| l.kind == "image" && !l.external) {
        let file = link.target.rsplit('/').next()?;
        slide_rels.push_str(&format!(
            r#"<Relationship Id="{}" Type="{rel}/image" Target="../media/{file}"/>"#,
            link.id
        ));
        if media.insert(link.target.clone()) {
            let mut bytes = Vec::new();
            if let Ok(entry) = archive.by_name(&link.target) {
                entry.take(64 << 20).read_to_end(&mut bytes).ok()?;
                put(&format!("ppt/media/{file}"), &bytes)?;
            }
        }
    }
    slide_rels.push_str("</Relationships>");
    for (i, slide) in slides.iter().enumerate() {
        let n = i + 1;
        put(&format!("ppt/slides/slide{n}.xml"), slide.as_bytes())?;
        put(&format!("ppt/slides/_rels/slide{n}.xml.rels"), slide_rels.as_bytes())?;
        types.push_str(&format!(r#"<Override PartName="/ppt/slides/slide{n}.xml" ContentType="{ct}.presentationml.slide+xml"/>"#));
        ids.push_str(&format!(r#"<p:sldId id="{}" r:id="rIdS{n}"/>"#, 256 + i));
        deck_rels.push_str(&format!(r#"<Relationship Id="rIdS{n}" Type="{rel}/slide" Target="slides/slide{n}.xml"/>"#));
    }
    types.push_str("</Types>");
    deck_rels.push_str("</Relationships>");
    let theme = read_text(archive, "xl/theme/theme1.xml")
        .unwrap_or_else(|| include_str!("default_theme.xml").to_owned());
    // Excelの図形の既定文字サイズは11pt(PowerPointは18pt)
    let level = r#"<a:lvl1pPr><a:defRPr sz="1100"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/></a:defRPr></a:lvl1pPr>"#;
    let tree = r#"<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld>"#;
    let emu = |v: f64| (v * EMU).ceil() as i64;
    put("[Content_Types].xml", types.as_bytes())?;
    put("_rels/.rels", format!(r#"{rels_open}<Relationship Id="rId1" Type="{rel}/officeDocument" Target="ppt/presentation.xml"/></Relationships>"#).as_bytes())?;
    put("ppt/presentation.xml", format!(r#"{head}<p:presentation {ns}><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst><p:sldIdLst>{ids}</p:sldIdLst><p:sldSz cx="{}" cy="{}"/><p:notesSz cx="6858000" cy="9144000"/><p:defaultTextStyle>{level}</p:defaultTextStyle></p:presentation>"#, emu(width), emu(height)).as_bytes())?;
    put("ppt/_rels/presentation.xml.rels", deck_rels.as_bytes())?;
    put("ppt/theme/theme1.xml", theme.as_bytes())?;
    put("ppt/slideMasters/slideMaster1.xml", format!(r#"{head}<p:sldMaster {ns}>{tree}<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst><p:txStyles><p:titleStyle/><p:bodyStyle/><p:otherStyle>{level}</p:otherStyle></p:txStyles></p:sldMaster>"#).as_bytes())?;
    put("ppt/slideMasters/_rels/slideMaster1.xml.rels", format!(r#"{rels_open}<Relationship Id="rId1" Type="{rel}/slideLayout" Target="../slideLayouts/slideLayout1.xml"/><Relationship Id="rId2" Type="{rel}/theme" Target="../theme/theme1.xml"/></Relationships>"#).as_bytes())?;
    put("ppt/slideLayouts/slideLayout1.xml", format!(r#"{head}<p:sldLayout {ns} type="blank">{tree}</p:sldLayout>"#).as_bytes())?;
    put("ppt/slideLayouts/_rels/slideLayout1.xml.rels", format!(r#"{rels_open}<Relationship Id="rId1" Type="{rel}/slideMaster" Target="../slideMasters/slideMaster1.xml"/></Relationships>"#).as_bytes())?;
    Some(out.finish().ok()?.into_inner())
}
````

### ファイル: `crates/office-render/src/fonts.rs`

````rust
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
````

### ファイル: `crates/office-render/src/pdf.rs`

````rust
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
````

### ファイル: `crates/office-render/tests/formats.rs`

````rust
//! 旧形式・パスワード付き・PDF の見本(tests/fixtures、scripts/make_fixtures.ps1 で作成)を
//! 実際に開いて描けることを確かめる。パスワードはすべて「peek」。

use std::path::PathBuf;

use office_render::engine::{
    self, Document, Job, Meta, OpenError, SheetView, open_document_with_password, render,
};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

fn open(name: &str, password: Option<&str>) -> Result<(Document, Meta), OpenError> {
    engine::use_system_fonts();
    open_document_with_password(&fixture(name), password)
}

/// 白くない画素の割合。何かが描かれていることを確かめる。
fn inked(document: &Document, job: Job) -> f64 {
    let (image, _, _) = render(document, job).expect("描画できない");
    assert!(image.width > 0 && image.height > 0);
    let dark = image.rgba.chunks(4).filter(|p| p[0] < 200 || p[1] < 200 || p[2] < 200).count();
    dark as f64 / (image.width * image.height) as f64
}

fn slide(index: usize) -> Job {
    Job::Slide { index, scale: 1.0 }
}

#[test]
fn old_excel_opens_with_its_sheets() {
    let (document, meta) = open("book.xls", None).unwrap();
    let Meta::Book { sheets, active } = meta else { panic!("ブックとして開けていない") };
    let names: Vec<_> = sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["売上", "メモ"]);
    assert_eq!(active, 0);
    let view = SheetView { sheet: 0, x: 0.0, y: 0.0, width: 400.0, height: 200.0, scale: 1.0 };
    assert!(inked(&document, Job::Sheet(view)) > 0.005);
}

#[test]
fn old_powerpoint_opens_with_its_slides() {
    let (document, meta) = open("deck.ppt", None).unwrap();
    let Meta::Deck { slides, width, height } = meta else { panic!("スライドとして開けていない") };
    assert_eq!(slides.len(), 2);
    assert!(width > height);
    assert!(inked(&document, slide(0)) > 0.002);
    assert!(inked(&document, slide(1)) > 0.01);
}

#[test]
fn locked_excel_asks_for_the_password() {
    let error = open("locked.xlsx", None).err().unwrap();
    assert!(error.needs_password, "{}", error.message);
    assert_eq!(error.message, "パスワードがかかっています");
    let error = open("locked.xlsx", Some("wrong")).err().unwrap();
    assert!(error.needs_password);
    assert_eq!(error.message, "パスワードが違います");
    let (_, meta) = open("locked.xlsx", Some("peek")).unwrap();
    assert!(matches!(meta, Meta::Book { ref sheets, .. } if sheets.len() == 2));
}

#[test]
fn locked_powerpoint_opens_with_the_password() {
    assert!(open("locked.pptx", None).err().unwrap().needs_password);
    let (document, meta) = open("locked.pptx", Some("peek")).unwrap();
    assert!(matches!(meta, Meta::Deck { ref slides, .. } if slides.len() == 2));
    assert!(inked(&document, slide(1)) > 0.01);
}

#[test]
fn locked_old_excel_is_reported_as_unsupported() {
    let error = open("locked.xls", Some("peek")).err().unwrap();
    assert!(!error.needs_password);
    assert!(error.message.contains("対応していません"), "{}", error.message);
}

#[test]
fn pdf_pages_open_as_slides() {
    let (document, meta) = open("doc.pdf", None).unwrap();
    let Meta::Deck { slides, width, height } = meta else { panic!("ページとして開けていない") };
    assert_eq!(slides.len(), 2);
    // A4縦: 595 x 842pt = 793 x 1123px
    assert!((width - 793.3).abs() < 1.0 && (height - 1122.7).abs() < 1.0, "{width} x {height}");
    assert!(inked(&document, slide(0)) > 0.001);
    let (image, _, _) = render(&document, Job::Slide { index: 1, scale: 0.5 }).unwrap();
    assert!(image.width.abs_diff(397) <= 1 && image.height.abs_diff(561) <= 1, "{} x {}", image.width, image.height);
    assert!(render(&document, slide(2)).is_err());
}

#[test]
fn locked_pdf_opens_with_the_password() {
    let error = open("locked.pdf", None).err().unwrap();
    assert!(error.needs_password);
    assert_eq!(open("locked.pdf", Some("nope")).err().unwrap().message, "パスワードが違います");
    let (document, _) = open("locked.pdf", Some("peek")).unwrap();
    let (image, _, _) = render(&document, slide(0)).unwrap();
    // 左上寄りの緑の四角(72,600 から 300x120pt)の中ほど
    let (x, y) = (200 * image.width / 595, (842 - 660) * image.height / 842);
    let p = &image.rgba[(y * image.width + x) * 4..][..4];
    // 塗りの色は 0.11 0.43 0.33 = (28, 110, 84)
    let near = |a: u8, b: u8| a.abs_diff(b) <= 3;
    assert!(near(p[0], 28) && near(p[1], 110) && near(p[2], 84), "塗りの色ではない: {p:?}");
}
````

### ファイル: `crates/office-render/examples/render.rs`

````rust
//! 画面なしで描画を確かめる: cargo run -p office-render --example render -- 入力ファイル 出力フォルダ [パスワード]
use office_render::engine::*;
use std::time::Instant;

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let t = Instant::now();
    use_system_fonts();
    println!("fonts {:?}", t.elapsed());
    let t = Instant::now();
    let (doc, meta) = open_document_with_password(args[1].as_ref(), args.get(3).map(String::as_str)).unwrap();
    println!("open {:?}", t.elapsed());
    let jobs: Vec<Job> = match &meta {
        Meta::Book { sheets, .. } => sheets
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.name.is_empty())
            .map(|(sheet, s)| {
                println!("{s:?}");
                Job::Sheet(SheetView { sheet, x: 0., y: 0., width: 1300., height: 800., scale: 1.0 })
            })
            .collect(),
        Meta::Deck { slides, width, height } => {
            println!("{width}x{height}");
            (0..slides.len()).map(|index| Job::Slide { index, scale: 1.0 }).collect()
        }
    };
    for (n, job) in jobs.into_iter().enumerate() {
        for pass in 0..2 {
            let t = Instant::now();
            match render(&doc, job) {
                Ok((image, _, notes)) => {
                    println!("{n} pass{pass} {:?} {}x{} {notes:?}", t.elapsed(), image.width, image.height);
                    let out = std::fs::File::create(format!("{}/{n:02}.png", args[2])).unwrap();
                    let mut enc = png::Encoder::new(out, image.width as u32, image.height as u32);
                    enc.set_color(png::ColorType::Rgba);
                    enc.write_header().unwrap().write_image_data(&image.rgba).unwrap();
                }
                Err(e) => println!("{n} ERROR {e}"),
            }
        }
    }
}
````

### ファイル: `crates/office-render/src/default_theme.xml`

````xml
<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Office Theme"><a:themeElements><a:clrScheme name="Office"><a:dk1><a:sysClr val="windowText" lastClr="000000"/></a:dk1><a:lt1><a:sysClr val="window" lastClr="FFFFFF"/></a:lt1><a:dk2><a:srgbClr val="1F497D"/></a:dk2><a:lt2><a:srgbClr val="EEECE1"/></a:lt2><a:accent1><a:srgbClr val="4F81BD"/></a:accent1><a:accent2><a:srgbClr val="C0504D"/></a:accent2><a:accent3><a:srgbClr val="9BBB59"/></a:accent3><a:accent4><a:srgbClr val="8064A2"/></a:accent4><a:accent5><a:srgbClr val="4BACC6"/></a:accent5><a:accent6><a:srgbClr val="F79646"/></a:accent6><a:hlink><a:srgbClr val="0000FF"/></a:hlink><a:folHlink><a:srgbClr val="800080"/></a:folHlink></a:clrScheme><a:fontScheme name="Office"><a:majorFont><a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/><a:font script="Jpan" typeface="ＭＳ Ｐゴシック"/><a:font script="Hang" typeface="맑은 고딕"/><a:font script="Hans" typeface="宋体"/><a:font script="Hant" typeface="新細明體"/><a:font script="Arab" typeface="Times New Roman"/><a:font script="Hebr" typeface="Times New Roman"/><a:font script="Thai" typeface="Angsana New"/><a:font script="Ethi" typeface="Nyala"/><a:font script="Beng" typeface="Vrinda"/><a:font script="Gujr" typeface="Shruti"/><a:font script="Khmr" typeface="MoolBoran"/><a:font script="Knda" typeface="Tunga"/><a:font script="Guru" typeface="Raavi"/><a:font script="Cans" typeface="Euphemia"/><a:font script="Cher" typeface="Plantagenet Cherokee"/><a:font script="Yiii" typeface="Microsoft Yi Baiti"/><a:font script="Tibt" typeface="Microsoft Himalaya"/><a:font script="Thaa" typeface="MV Boli"/><a:font script="Deva" typeface="Mangal"/><a:font script="Telu" typeface="Gautami"/><a:font script="Taml" typeface="Latha"/><a:font script="Syrc" typeface="Estrangelo Edessa"/><a:font script="Orya" typeface="Kalinga"/><a:font script="Mlym" typeface="Kartika"/><a:font script="Laoo" typeface="DokChampa"/><a:font script="Sinh" typeface="Iskoola Pota"/><a:font script="Mong" typeface="Mongolian Baiti"/><a:font script="Viet" typeface="Times New Roman"/><a:font script="Uigh" typeface="Microsoft Uighur"/><a:font script="Geor" typeface="Sylfaen"/></a:majorFont><a:minorFont><a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/><a:font script="Jpan" typeface="ＭＳ Ｐゴシック"/><a:font script="Hang" typeface="맑은 고딕"/><a:font script="Hans" typeface="宋体"/><a:font script="Hant" typeface="新細明體"/><a:font script="Arab" typeface="Arial"/><a:font script="Hebr" typeface="Arial"/><a:font script="Thai" typeface="Cordia New"/><a:font script="Ethi" typeface="Nyala"/><a:font script="Beng" typeface="Vrinda"/><a:font script="Gujr" typeface="Shruti"/><a:font script="Khmr" typeface="DaunPenh"/><a:font script="Knda" typeface="Tunga"/><a:font script="Guru" typeface="Raavi"/><a:font script="Cans" typeface="Euphemia"/><a:font script="Cher" typeface="Plantagenet Cherokee"/><a:font script="Yiii" typeface="Microsoft Yi Baiti"/><a:font script="Tibt" typeface="Microsoft Himalaya"/><a:font script="Thaa" typeface="MV Boli"/><a:font script="Deva" typeface="Mangal"/><a:font script="Telu" typeface="Gautami"/><a:font script="Taml" typeface="Latha"/><a:font script="Syrc" typeface="Estrangelo Edessa"/><a:font script="Orya" typeface="Kalinga"/><a:font script="Mlym" typeface="Kartika"/><a:font script="Laoo" typeface="DokChampa"/><a:font script="Sinh" typeface="Iskoola Pota"/><a:font script="Mong" typeface="Mongolian Baiti"/><a:font script="Viet" typeface="Arial"/><a:font script="Uigh" typeface="Microsoft Uighur"/><a:font script="Geor" typeface="Sylfaen"/></a:minorFont></a:fontScheme><a:fmtScheme name="Office"><a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:gradFill rotWithShape="1"><a:gsLst><a:gs pos="0"><a:schemeClr val="phClr"><a:tint val="50000"/><a:satMod val="300000"/></a:schemeClr></a:gs><a:gs pos="35000"><a:schemeClr val="phClr"><a:tint val="37000"/><a:satMod val="300000"/></a:schemeClr></a:gs><a:gs pos="100000"><a:schemeClr val="phClr"><a:tint val="15000"/><a:satMod val="350000"/></a:schemeClr></a:gs></a:gsLst><a:lin ang="16200000" scaled="1"/></a:gradFill><a:gradFill rotWithShape="1"><a:gsLst><a:gs pos="0"><a:schemeClr val="phClr"><a:tint val="100000"/><a:shade val="100000"/><a:satMod val="130000"/></a:schemeClr></a:gs><a:gs pos="100000"><a:schemeClr val="phClr"><a:tint val="50000"/><a:shade val="100000"/><a:satMod val="350000"/></a:schemeClr></a:gs></a:gsLst><a:lin ang="16200000" scaled="0"/></a:gradFill></a:fillStyleLst><a:lnStyleLst><a:ln w="9525" cap="flat" cmpd="sng" algn="ctr"><a:solidFill><a:schemeClr val="phClr"><a:shade val="95000"/><a:satMod val="105000"/></a:schemeClr></a:solidFill><a:prstDash val="solid"/></a:ln><a:ln w="25400" cap="flat" cmpd="sng" algn="ctr"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:prstDash val="solid"/></a:ln><a:ln w="38100" cap="flat" cmpd="sng" algn="ctr"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:prstDash val="solid"/></a:ln></a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst><a:outerShdw blurRad="40000" dist="20000" dir="5400000" rotWithShape="0"><a:srgbClr val="000000"><a:alpha val="38000"/></a:srgbClr></a:outerShdw></a:effectLst></a:effectStyle><a:effectStyle><a:effectLst><a:outerShdw blurRad="40000" dist="23000" dir="5400000" rotWithShape="0"><a:srgbClr val="000000"><a:alpha val="35000"/></a:srgbClr></a:outerShdw></a:effectLst></a:effectStyle><a:effectStyle><a:effectLst><a:outerShdw blurRad="40000" dist="23000" dir="5400000" rotWithShape="0"><a:srgbClr val="000000"><a:alpha val="35000"/></a:srgbClr></a:outerShdw></a:effectLst><a:scene3d><a:camera prst="orthographicFront"><a:rot lat="0" lon="0" rev="0"/></a:camera><a:lightRig rig="threePt" dir="t"><a:rot lat="0" lon="0" rev="1200000"/></a:lightRig></a:scene3d><a:sp3d><a:bevelT w="63500" h="25400"/></a:sp3d></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:gradFill rotWithShape="1"><a:gsLst><a:gs pos="0"><a:schemeClr val="phClr"><a:tint val="40000"/><a:satMod val="350000"/></a:schemeClr></a:gs><a:gs pos="40000"><a:schemeClr val="phClr"><a:tint val="45000"/><a:shade val="99000"/><a:satMod val="350000"/></a:schemeClr></a:gs><a:gs pos="100000"><a:schemeClr val="phClr"><a:shade val="20000"/><a:satMod val="255000"/></a:schemeClr></a:gs></a:gsLst><a:path path="circle"><a:fillToRect l="50000" t="-80000" r="50000" b="180000"/></a:path></a:gradFill><a:gradFill rotWithShape="1"><a:gsLst><a:gs pos="0"><a:schemeClr val="phClr"><a:tint val="80000"/><a:satMod val="300000"/></a:schemeClr></a:gs><a:gs pos="100000"><a:schemeClr val="phClr"><a:shade val="30000"/><a:satMod val="200000"/></a:schemeClr></a:gs></a:gsLst><a:path path="circle"><a:fillToRect l="50000" t="50000" r="50000" b="50000"/></a:path></a:gradFill></a:bgFillStyleLst></a:fmtScheme></a:themeElements><a:objectDefaults><a:spDef><a:spPr/><a:bodyPr/><a:lstStyle/><a:style><a:lnRef idx="1"><a:schemeClr val="accent1"/></a:lnRef><a:fillRef idx="3"><a:schemeClr val="accent1"/></a:fillRef><a:effectRef idx="2"><a:schemeClr val="accent1"/></a:effectRef><a:fontRef idx="minor"><a:schemeClr val="lt1"/></a:fontRef></a:style></a:spDef><a:lnDef><a:spPr/><a:bodyPr/><a:lstStyle/><a:style><a:lnRef idx="2"><a:schemeClr val="accent1"/></a:lnRef><a:fillRef idx="0"><a:schemeClr val="accent1"/></a:fillRef><a:effectRef idx="1"><a:schemeClr val="accent1"/></a:effectRef><a:fontRef idx="minor"><a:schemeClr val="tx1"/></a:fontRef></a:style></a:lnDef></a:objectDefaults><a:extraClrSchemeLst/></a:theme>
````

### ファイル: `LICENSE`

````text
MIT License

Copyright (c) 2026 reOfficePeak contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

### ファイル: `crates/office-render/LICENSE`

````text
MIT License

Copyright (c) 2026 reOfficePeak contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

### ファイル: `scripts/third_party_licenses.py`

````python
"""Windows 用 exe に組み込むライブラリのライセンス文を1つのテキストにまとめる。

使い方(プロジェクトのフォルダで):
    py -3 -I scripts/third_party_licenses.py dist/THIRD-PARTY-LICENSES.txt

cargo metadata で Windows 向けの通常の依存(ビルド時・テスト時だけのものを除く)をたどり、
各クレートの LICENSE / COPYING / NOTICE などのファイルをそのまま書き写す。通信はしない。
"""

import json
import pathlib
import subprocess
import sys

TARGET = "x86_64-pc-windows-msvc"
NAMES = ("license", "licence", "copying", "notice", "unlicense", "copyright")
MIT_TEXT = """Copyright (c) {holder}

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE."""


def license_files(package):
    root = pathlib.Path(package["manifest_path"]).parent
    found = []
    if package.get("license_file"):
        found.append(root / package["license_file"])
    for path in sorted(root.iterdir()):
        if path.is_file() and path.name.lower().startswith(NAMES) and path not in found:
            found.append(path)
    # 組み込みのフォントなどに付いたライセンス(例: hayro-font の assets/LICENSE_FOXIT)
    for folder in sorted(p for p in root.iterdir() if p.is_dir() and p.name not in ("src", "tests", "benches", "examples", "target")):
        for path in sorted(folder.iterdir()):
            if path.is_file() and path.name.lower().startswith(NAMES) and path.suffix != ".rs":
                found.append(path)
    return found


def main():
    out = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "THIRD-PARTY-LICENSES.txt")
    meta = json.loads(
        subprocess.run(
            ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", TARGET],
            check=True, capture_output=True, text=True, encoding="utf-8",
        ).stdout
    )
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    root = meta["resolve"]["root"]

    # 通常の依存だけをたどる(dev / build の依存は exe に入らない)
    seen, stack = set(), [root]
    while stack:
        node = nodes[stack.pop()]
        for dep in node["deps"]:
            if any(k["kind"] is None for k in dep["dep_kinds"]) and dep["pkg"] not in seen:
                seen.add(dep["pkg"])
                stack.append(dep["pkg"])

    chosen = sorted((packages[i] for i in seen), key=lambda p: (p["name"], p["version"]))
    missing = []
    lines = [
        "reOfficePeak (office-peek.exe) に組み込んでいるライブラリのライセンス",
        "Third-party licenses of the libraries built into office-peek.exe",
        f"{len(chosen)} crates",
        "",
    ]
    for p in chosen:
        lines += ["=" * 78, f"{p['name']} {p['version']}", f"License: {p.get('license') or '(none)'}"]
        if p.get("repository"):
            lines.append(f"Repository: {p['repository']}")
        files = license_files(p)
        if not files:
            # ライセンス文のファイルを含まないクレート。Apache-2.0 を選べるなら末尾の全文、
            # MIT だけなら作者名を入れた MIT の文を載せる
            missing.append(p["name"])
            if "Apache-2.0" in (p.get("license") or ""):
                lines.append("Used under: Apache-2.0 (全文はこのファイルの末尾)")
            else:
                authors = ", ".join(a.split(" <")[0] for a in p.get("authors") or []) or f"the {p['name']} authors"
                lines += ["Used under: MIT", "", MIT_TEXT.format(holder=authors)]
            lines.append("")
            continue
        for f in files:
            name = f.relative_to(pathlib.Path(p["manifest_path"]).parent).as_posix()
            lines += ["", f"--- {name} ---", f.read_text(encoding="utf-8", errors="replace").rstrip()]
        lines.append("")
    # Apache License 2.0 の全文。依存クレートの LICENSE-APACHE から取る
    apache = next(
        (
            text
            for p in chosen
            for f in license_files(p)
            if "apache" in f.name.lower()
            and "TERMS AND CONDITIONS FOR USE" in (text := f.read_text(encoding="utf-8", errors="replace"))
        ),
        None,
    )
    if apache is None:
        sys.exit("Apache License 2.0 の全文が見つかりません")
    lines += ["=" * 78, "Apache License 2.0 (full text)", "", apache.rstrip(), ""]

    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\r\n")
    print(f"{out}: {len(chosen)} crates, ライセンス文なし {len(missing)}: {' '.join(missing)}")


if __name__ == "__main__":
    main()
````

### ファイル: `scripts/make_dist.ps1`

````powershell
# 配布用 zip を dist\ に作る(GitHub の Releases に添付する)。
# 使い方(プロジェクトのフォルダで): powershell -ExecutionPolicy Bypass -File scripts\make_dist.ps1
# 中身: office-peek.exe、README.md、LICENSE、THIRD-PARTY-LICENSES.txt
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)

$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$name = "office-peek-$version-windows-x64"

# exe にはソースの場所が残る。ユーザー名が入らないよう、ユーザーのフォルダを別の名前に置き換える。
$env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=C:\build"
try { cargo build --release --locked } finally { Remove-Item Env:CARGO_ENCODED_RUSTFLAGS }
if ($LASTEXITCODE -ne 0) { throw "ビルドに失敗しました" }

# 置き換えの漏れがあれば、配布物を作らずに止める。
$bytes = [IO.File]::ReadAllBytes("$PWD\target\release\office-peek.exe")
foreach ($encoding in 'iso-8859-1', 'utf-16') {
    $text = [Text.Encoding]::GetEncoding($encoding).GetString($bytes)
    if ($text.IndexOf($env:USERPROFILE, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
        throw "exe にユーザーのフォルダ名が残っています ($encoding)"
    }
}

$stage = "dist\$name"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force $stage | Out-Null
py -3 -I scripts\third_party_licenses.py "$stage\THIRD-PARTY-LICENSES.txt"
if ($LASTEXITCODE -ne 0) { throw "ライセンス文をまとめられませんでした" }
Copy-Item target\release\office-peek.exe, README.md, LICENSE $stage

$zip = "dist\$name.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path $stage -DestinationPath $zip
Remove-Item -Recurse -Force $stage
"{0}  {1:N0} bytes" -f $zip, (Get-Item $zip).Length
````

### ファイル: `scripts/make_fixtures.ps1`

````powershell
# テスト用の見本ファイルを作り直す(Office の入った Windows で実行する)。
# 使い方(プロジェクトのフォルダで): powershell -ExecutionPolicy Bypass -File scripts\make_fixtures.ps1
# 出力先: crates\office-render\tests\fixtures\  パスワードはすべて「peek」
#   book.xls      旧形式の Excel(2シート、日本語と数値と結合セル)
#   locked.xls    パスワード付きの旧形式 Excel(開けないことを確かめる)
#   deck.ppt      旧形式の PowerPoint(2枚)
#   locked.xlsx   パスワード付きの Excel
#   locked.pptx   パスワード付きの PowerPoint
#   doc.pdf       PowerPoint で作った PDF(日本語、A4縦の2ページ)
#   locked.pdf    パスワード付きの PDF(scripts\lock_pdf.py で作る)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
$out = (New-Item -ItemType Directory -Force 'crates\office-render\tests\fixtures').FullName
$password = 'peek'

function Add-Sheets($book) {
    $first = $book.Worksheets.Item(1)
    $first.Name = '売上'
    $first.Range('A1').Value2 = '支店別の売上'
    $first.Range('A1:C1').Merge()
    $first.Range('A2').Value2 = '支店'
    $first.Range('B2').Value2 = '4月'
    $first.Range('C2').Value2 = '5月'
    $rows = @(@('東京', 120, 135), @('大阪', 98, 101), @('名古屋', 64, 70))
    for ($i = 0; $i -lt $rows.Count; $i++) {
        $row = $i + 3
        $first.Range("A$row").Value2 = [string]$rows[$i][0]
        $first.Range("B$row").Value2 = [double]$rows[$i][1]
        $first.Range("C$row").Value2 = [double]$rows[$i][2]
    }
    $first.Range('A2:C2').Interior.Color = 0xD9EAD3
    $first.Range('B6').Formula = '=SUM(B3:B5)'
    $second = $book.Worksheets.Add([Type]::Missing, $first)
    $second.Name = 'メモ'
    $second.Range('B2').Value2 = '2枚目のシート'
}

$excel = New-Object -ComObject Excel.Application
try {
    $excel.Visible = $false
    $excel.DisplayAlerts = $false
    foreach ($item in @(@('book.xls', 56, ''), @('locked.xls', 56, $password), @('locked.xlsx', 51, $password))) {
        $book = $excel.Workbooks.Add()
        Add-Sheets $book
        $book.Worksheets.Item(1).Activate()
        $path = Join-Path $out $item[0]
        if (Test-Path $path) { Remove-Item $path }
        if ($item[2]) { $book.SaveAs($path, $item[1], $item[2]) } else { $book.SaveAs($path, $item[1]) }
        $book.Close($false)
    }
} finally {
    $excel.Quit()
    [void][Runtime.InteropServices.Marshal]::ReleaseComObject($excel)
}

$powerpoint = New-Object -ComObject PowerPoint.Application
try {
    foreach ($item in @(@('deck.ppt', 1, ''), @('locked.pptx', 24, $password))) {
        # 2つ目の引数 0 = 窓を出さずに作る
        $deck = $powerpoint.Presentations.Add(0)
        $title = $deck.Slides.Add(1, 1)
        $title.Shapes.Item(1).TextFrame.TextRange.Text = '旧形式のスライド'
        $title.Shapes.Item(2).TextFrame.TextRange.Text = 'Office Peek の見本'
        $body = $deck.Slides.Add(2, 2)
        $body.Shapes.Item(1).TextFrame.TextRange.Text = '2枚目'
        $body.Shapes.Item(2).TextFrame.TextRange.Text = "箇条書き1`r箇条書き2"
        $shape = $body.Shapes.AddShape(1, 520, 300, 160, 100)
        $shape.Fill.ForeColor.RGB = 0x536E1B
        if ($item[2]) { $deck.Password = $item[2] }
        $path = Join-Path $out $item[0]
        if (Test-Path $path) { Remove-Item $path }
        $deck.SaveAs($path, $item[1])
        $deck.Close()
    }
} finally {
    $powerpoint.Quit()
    [void][Runtime.InteropServices.Marshal]::ReleaseComObject($powerpoint)
}

$powerpoint = New-Object -ComObject PowerPoint.Application
try {
    # 縦長(A4)の2ページの PDF。PowerPoint で作り、フォントは埋め込まれる
    $deck = $powerpoint.Presentations.Add(0)
    $deck.PageSetup.SlideWidth = 595
    $deck.PageSetup.SlideHeight = 842
    foreach ($text in @("PDF の見本`r1ページ目の本文です。", '2ページ目です。')) {
        $page = $deck.Slides.Add($deck.Slides.Count + 1, 12)
        $box = $page.Shapes.AddTextbox(1, 60, 60, 475, 200)
        $box.TextFrame.TextRange.Text = $text
        $box.TextFrame.TextRange.Font.Size = 24
    }
    $path = Join-Path $out 'doc.pdf'
    if (Test-Path $path) { Remove-Item $path }
    $deck.SaveAs($path, 32)
    $deck.Close()
} finally {
    $powerpoint.Quit()
    [void][Runtime.InteropServices.Marshal]::ReleaseComObject($powerpoint)
}

# COM の参照を手放して、Office が残らないようにする
[GC]::Collect()
[GC]::WaitForPendingFinalizers()

py -3 -I scripts\lock_pdf.py (Join-Path $out 'locked.pdf') $password
if ($LASTEXITCODE -ne 0) { throw 'locked.pdf を作れませんでした' }
Get-ChildItem $out | Select-Object Name, Length
````

### ファイル: `scripts/lock_pdf.py`

````python
"""テスト用の、パスワード付き PDF を作る(標準ライブラリだけで書く)。

使い方: py -3 -I scripts/lock_pdf.py 出力.pdf パスワード
1ページに四角と英字の1行を描き、RC4 128bit(暗号化の版3)で暗号化する。
"""

import hashlib
import sys

PAD = bytes.fromhex(
    "28BF4E5E4E758A4164004E56FFFA01082E2E00B6D0683E802F0CA9FE6453697A"
)
FILE_ID = bytes.fromhex("6F66666963652D7065656B2D74657374")  # 固定にして、毎回同じファイルになるようにする
PERMISSIONS = -4  # 印刷などをすべて許す


def rc4(key: bytes, data: bytes) -> bytes:
    s = list(range(256))
    j = 0
    for i in range(256):
        j = (j + s[i] + key[i % len(key)]) % 256
        s[i], s[j] = s[j], s[i]
    out = bytearray()
    i = j = 0
    for byte in data:
        i = (i + 1) % 256
        j = (j + s[i]) % 256
        s[i], s[j] = s[j], s[i]
        out.append(byte ^ s[(s[i] + s[j]) % 256])
    return bytes(out)


def padded(password: str) -> bytes:
    return (password.encode("latin-1") + PAD)[:32]


def owner_entry(owner: str, user: str) -> bytes:
    digest = hashlib.md5(padded(owner)).digest()
    for _ in range(50):
        digest = hashlib.md5(digest).digest()
    value = rc4(digest, padded(user))
    for round_ in range(1, 20):
        value = rc4(bytes(b ^ round_ for b in digest), value)
    return value


def file_key(user: str, o: bytes) -> bytes:
    data = padded(user) + o + PERMISSIONS.to_bytes(4, "little", signed=True) + FILE_ID
    digest = hashlib.md5(data).digest()
    for _ in range(50):
        digest = hashlib.md5(digest).digest()
    return digest


def user_entry(key: bytes) -> bytes:
    value = rc4(key, hashlib.md5(PAD + FILE_ID).digest())
    for round_ in range(1, 20):
        value = rc4(bytes(b ^ round_ for b in key), value)
    return value + bytes(16)


def object_key(key: bytes, number: int) -> bytes:
    salt = number.to_bytes(3, "little") + (0).to_bytes(2, "little")
    return hashlib.md5(key + salt).digest()[: min(len(key) + 5, 16)]


def main() -> None:
    out, password = sys.argv[1], sys.argv[2]
    o = owner_entry(password + "-owner", password)
    key = file_key(password, o)
    u = user_entry(key)

    content = (
        b"0.11 0.43 0.33 rg 72 600 300 120 re f\n"
        b"BT /F1 28 Tf 72 520 Td (Locked PDF for Office Peek) Tj ET\n"
    )
    objects = {
        1: b"<< /Type /Catalog /Pages 2 0 R >>",
        2: b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        3: b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] "
        b"/Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>",
        4: None,  # 中身(暗号化する)
        5: b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        6: b"<< /Filter /Standard /V 2 /R 3 /Length 128 /P %d /O <%s> /U <%s> >>"
        % (PERMISSIONS, o.hex().encode(), u.hex().encode()),
    }
    sealed = rc4(object_key(key, 4), content)
    objects[4] = b"<< /Length %d >>\nstream\n" % len(sealed) + sealed + b"\nendstream"

    body = bytearray(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n")
    offsets = {}
    for number in sorted(objects):
        offsets[number] = len(body)
        body += b"%d 0 obj\n" % number + objects[number] + b"\nendobj\n"
    xref = len(body)
    body += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objects) + 1)
    for number in sorted(objects):
        body += b"%010d 00000 n \n" % offsets[number]
    body += (
        b"trailer\n<< /Size %d /Root 1 0 R /Encrypt 6 0 R /ID [<%s> <%s>] >>\n"
        % (len(objects) + 1, FILE_ID.hex().encode(), FILE_ID.hex().encode())
    )
    body += b"startxref\n%d\n%%%%EOF\n" % xref
    with open(out, "wb") as f:
        f.write(body)


if __name__ == "__main__":
    main()
````

### ファイル: `README.md`

````markdown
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
````
