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
