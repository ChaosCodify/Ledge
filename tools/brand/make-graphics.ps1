# Makes every picture the project needs: the GitHub preview card, the wide
# banner, the icon sizes and the two app screenshots that go on the site.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools/brand/make-graphics.ps1
#
# It draws with System.Drawing, so it needs no browser, no network and no
# packages. Output goes to assets/brand/.

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$out = Join-Path $root 'assets\brand'
$shotPath = Join-Path $root 'site\img\app.png'
$iconPath = Join-Path $root 'app-icon.png'
New-Item -ItemType Directory -Force -Path $out | Out-Null

$ink = [System.Drawing.ColorTranslator]::FromHtml('#17262e')
$teal = [System.Drawing.ColorTranslator]::FromHtml('#2c6280')
$cream = [System.Drawing.ColorTranslator]::FromHtml('#f5efe1')
$paper = [System.Drawing.ColorTranslator]::FromHtml('#fbf8f1')
$muted = [System.Drawing.ColorTranslator]::FromHtml('#5b6f7a')
$line = [System.Drawing.ColorTranslator]::FromHtml('#e4dbc9')
$sheet = [System.Drawing.ColorTranslator]::FromHtml('#e0e0e0')

function New-RoundedPath([single]$x, [single]$y, [single]$w, [single]$h, [single]$r) {
  $p = New-Object System.Drawing.Drawing2D.GraphicsPath
  $d = $r * 2
  $p.AddArc($x, $y, $d, $d, 180, 90)
  $p.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
  $p.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90)
  $p.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
  $p.CloseFigure()
  return $p
}

function New-Canvas([int]$w, [int]$h, $bg) {
  $bmp = New-Object System.Drawing.Bitmap $w, $h
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
  $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
  $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
  $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::ClearTypeGridFit
  $g.Clear($bg)
  return @($bmp, $g)
}

function Write-Text($g, [string]$text, [single]$x, [single]$y, [single]$size, $brush, [bool]$bold = $false) {
  $style = if ($bold) { [System.Drawing.FontStyle]::Bold } else { [System.Drawing.FontStyle]::Regular }
  $font = New-Object System.Drawing.Font 'Segoe UI', $size, $style, ([System.Drawing.GraphicsUnit]::Pixel)
  $g.DrawString($text, $font, $brush, $x, $y + 2)
  $font.Dispose()
}

function Measure-Text($g, [string]$text, [single]$size, [bool]$bold = $false) {
  $style = if ($bold) { [System.Drawing.FontStyle]::Bold } else { [System.Drawing.FontStyle]::Regular }
  $font = New-Object System.Drawing.Font 'Segoe UI', $size, $style, ([System.Drawing.GraphicsUnit]::Pixel)
  $s = $g.MeasureString($text, $font)
  $font.Dispose()
  return $s
}

# The logo mark: a teal tile with five cream squares, from src/logo.svg.
function Write-Mark($g, [single]$x, [single]$y, [single]$s) {
  $r = $s * 0.22
  $path = New-RoundedPath $x $y $s $s $r
  $g.FillPath((New-Object System.Drawing.SolidBrush $teal), $path)
  $path.Dispose()
  $cell = $s * 0.2125
  $gap = $s * 0.0375
  $pad = $s * 0.14375
  $br = New-Object System.Drawing.SolidBrush $cream
  $spots = @(0, 0), (0, 1), (0, 2), (1, 2), (2, 2)
  foreach ($sp in $spots) {
    $cx = $x + $pad + $sp[0] * ($cell + $gap)
    $cy = $y + $pad + $sp[1] * ($cell + $gap)
    $p = New-RoundedPath $cx $cy $cell $cell ($cell * 0.2)
    $g.FillPath($br, $p)
    $p.Dispose()
  }
  $br.Dispose()
}

function Write-Chip($g, [string]$text, [single]$x, [single]$y, [single]$size) {
  $m = Measure-Text $g $text $size $true
  $w = $m.Width + 30
  $h = 36
  $p = New-RoundedPath $x $y $w $h ($h / 2)
  $g.FillPath((New-Object System.Drawing.SolidBrush $cream), $p)
  $g.DrawPath((New-Object System.Drawing.Pen $line, 1), $p)
  $p.Dispose()
  Write-Text $g $text ($x + 15) ($y + 7) $size (New-Object System.Drawing.SolidBrush $teal) $true
  return $w
}

# The app window, scaled to fit, with rounded corners and a light border.
function Write-Screenshot($g, [string]$path, [single]$x, [single]$y, [single]$w, [single]$h) {
  $img = [System.Drawing.Image]::FromFile($path)
  $p = New-RoundedPath $x $y $w $h 14
  $g.FillPath((New-Object System.Drawing.SolidBrush $sheet), $p)
  $old = $g.Clip
  $g.SetClip($p)
  $scale = [Math]::Max($w / $img.Width, $h / $img.Height)
  $dw = $img.Width * $scale
  $dh = $img.Height * $scale
  $g.DrawImage($img, [single]($x + ($w - $dw) / 2), [single]($y + ($h - $dh) / 2), [single]$dw, [single]$dh)
  $g.Clip = $old
  $g.DrawPath((New-Object System.Drawing.Pen $line, 1.5), $p)
  $p.Dispose()
  $img.Dispose()
}

# ---------------------------------------------------------------- social card
# 1280x640 is the size GitHub asks for a social preview, and it also works as a
# link preview image for the site.
$card = New-Canvas 1280 640 $paper
$bmp = $card[0]; $g = $card[1]

# A quiet grid of cells, taken from the logo mark, at the right edge.
$cellBrush = New-Object System.Drawing.SolidBrush $cream
foreach ($pt in @(@(1100, -14), @(1168, 54), @(1168, 122), @(1100, 190), @(1200, 258), @(1116, 326), @(1184, 394), @(1100, 462), @(1168, 530), @(1216, 598))) {
  $p = New-RoundedPath $pt[0] $pt[1] 56 56 12
  $g.FillPath($cellBrush, $p)
  $p.Dispose()
}
$cellBrush.Dispose()

Write-Mark $g 64 86 52
Write-Text $g 'Ledge' 128 92 30 (New-Object System.Drawing.SolidBrush $ink) $true
Write-Text $g 'A spreadsheet that' 64 168 58 (New-Object System.Drawing.SolidBrush $ink) $true
Write-Text $g 'never calls home.' 64 234 58 (New-Object System.Drawing.SolidBrush $teal) $true
$mutedBrush = New-Object System.Drawing.SolidBrush $muted
Write-Text $g 'Opens and saves real .xlsx files on your own' 64 330 20 $mutedBrush
Write-Text $g 'computer. No account, no cloud, no telemetry.' 64 358 20 $mutedBrush
Write-Text $g 'Works with the network off.' 64 386 20 $mutedBrush

$cx = 64.0
foreach ($label in @('Offline', '.xlsx', 'Windows + browser', 'Beta')) {
  $w = Write-Chip $g $label $cx 466 15
  $cx += $w + 10
}
Write-Text $g 'chaoscodify.github.io/Ledge' 64 540 17 (New-Object System.Drawing.SolidBrush $teal) $true

Write-Screenshot $g $shotPath 646 118 700 462

$bmp.Save((Join-Path $out 'card-1280x640.png'), [System.Drawing.Imaging.ImageFormat]::Png)
$g.Dispose(); $bmp.Dispose()

# --------------------------------------------------------------------- banner
# 1500x500 is the usual wide banner for software listings and README headers.
$wide = New-Canvas 1500 500 $paper
$bmp = $wide[0]; $g = $wide[1]
$g.FillRectangle((New-Object System.Drawing.SolidBrush $teal), 0, 0, 12, 500)

Write-Mark $g 56 66 44
Write-Text $g 'Ledge' 112 72 26 (New-Object System.Drawing.SolidBrush $ink) $true
Write-Text $g 'Spreadsheets that' 56 138 52 (New-Object System.Drawing.SolidBrush $ink) $true
Write-Text $g 'never call home.' 56 196 52 (New-Object System.Drawing.SolidBrush $teal) $true
Write-Text $g 'Opens and saves real .xlsx files on your own computer.' 56 278 19 $mutedBrush
Write-Text $g 'No account, no cloud, no telemetry.' 56 304 19 $mutedBrush
$row = @('Works offline', 'Windows + browser', 'Beta')
$rx = 56.0
foreach ($label in $row) {
  $mt = Measure-Text $g $label 15 $true
  Write-Text $g $label $rx 348 15 (New-Object System.Drawing.SolidBrush $teal) $true
  $rx += $mt.Width + 30
}

Write-Screenshot $g $shotPath 762 74 760 500

$bmp.Save((Join-Path $out 'banner-1500x500.png'), [System.Drawing.Imaging.ImageFormat]::Png)
$g.Dispose(); $bmp.Dispose()

# ---------------------------------------------------------------------- icons
$icon = [System.Drawing.Image]::FromFile($iconPath)
foreach ($size in @(1024, 512, 256, 128, 64, 32)) {
  $bmp = New-Object System.Drawing.Bitmap $size, $size
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
  $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
  $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
  $g.Clear([System.Drawing.Color]::Transparent)
  $g.DrawImage($icon, 0, 0, $size, $size)
  $bmp.Save((Join-Path $out ("icon-" + $size + ".png")), [System.Drawing.Imaging.ImageFormat]::Png)
  $g.Dispose(); $bmp.Dispose()
}
$icon.Dispose()

Get-ChildItem $out -Filter *.png | Sort-Object Name | ForEach-Object {
  $i = [System.Drawing.Image]::FromFile($_.FullName)
  "{0,-28} {1}x{2}  {3:N0} kB" -f $_.Name, $i.Width, $i.Height, ($_.Length / 1KB)
  $i.Dispose()
}
