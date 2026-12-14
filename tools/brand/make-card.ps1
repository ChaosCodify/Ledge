# Draws a 1280 x 640 share card for any of the projects, in the family look.
# No browser, no network, no packages: System.Drawing only.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools/brand/make-card.ps1 `
#     -Name "SH.MD" -Headline "A markdown editor with no network." `
#     -Sub "94 kB of interface. No framework, no CDN, no telemetry." `
#     -Mark lines -Out "C:\path\card-1280x640.png"

param(
  [Parameter(Mandatory = $true)][string]$Name,
  [Parameter(Mandatory = $true)][string]$Headline,
  [Parameter(Mandatory = $true)][string]$Sub,
  [Parameter(Mandatory = $true)][string]$Out,
  [ValidateSet('tile', 'lines', 'spark', 'whistle')][string]$Mark = 'tile'
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$ink = [System.Drawing.ColorTranslator]::FromHtml('#17262e')
$teal = [System.Drawing.ColorTranslator]::FromHtml('#2c6280')
$cream = [System.Drawing.ColorTranslator]::FromHtml('#f5efe1')
$paper = [System.Drawing.ColorTranslator]::FromHtml('#fbf8f1')
$muted = [System.Drawing.ColorTranslator]::FromHtml('#5b6f7a')
$line = [System.Drawing.ColorTranslator]::FromHtml('#e4dbc9')

function New-RoundedPath([single]$x, [single]$y, [single]$w, [single]$h, [single]$r) {
  $p = New-Object System.Drawing.Drawing2D.GraphicsPath
  $d = $r * 2
  if ($d -gt $w) { $d = $w }
  if ($d -gt $h) { $d = $h }
  $p.AddArc($x, $y, $d, $d, 180, 90)
  $p.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
  $p.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90)
  $p.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
  $p.CloseFigure()
  return $p
}

$W = 1280
$H = 640
$bmp = New-Object System.Drawing.Bitmap $W, $H
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
$g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
$g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::ClearTypeGridFit
$g.Clear($paper)

# The card: white, rounded, one thin border.
$cardPath = New-RoundedPath 40 40 ($W - 80) ($H - 80) 24
$g.FillPath((New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::White)), $cardPath)
$pen = New-Object System.Drawing.Pen $line, 2
$g.DrawPath($pen, $cardPath)
$cardPath.Dispose()

# The mark: 96 px teal tile with a cream shape, top left inside the card.
$mx = 96; $my = 96; $ms = 96
$tile = New-RoundedPath $mx $my $ms $ms ($ms * 0.22)
$g.FillPath((New-Object System.Drawing.SolidBrush $teal), $tile)
$tile.Dispose()
$creamBrush = New-Object System.Drawing.SolidBrush $cream
$g.FillRectangle($creamBrush, $mx + 24, $my + 24, 48, 8)

switch ($Mark) {
  'tile' {
    $cell = 15; $gap = 4; $pad = 22
    $spots = @(0, 0), (0, 1), (0, 2), (1, 2), (2, 2)
    foreach ($sp in $spots) {
      $p = New-RoundedPath ($mx + $pad + $sp[0] * ($cell + $gap)) ($my + $pad + $sp[1] * ($cell + $gap)) $cell $cell 3
      $g.FillPath($creamBrush, $p); $p.Dispose()
    }
  }
  'lines' {
    $g.FillRectangle($creamBrush, $mx + 22, $my + 30, 34, 8)
    $g.FillRectangle($creamBrush, $mx + 22, $my + 45, 50, 8)
    $g.FillRectangle($creamBrush, $mx + 22, $my + 60, 24, 8)
  }
  'spark' {
    $pts = @(
      [System.Drawing.PointF]::new($mx + 20, $my + 68),
      [System.Drawing.PointF]::new($mx + 44, $my + 30),
      [System.Drawing.PointF]::new($mx + 58, $my + 52),
      [System.Drawing.PointF]::new($mx + 78, $my + 34)
    )
    $sp = New-Object System.Drawing.Pen $cream, 8
    $sp.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
    $sp.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    $sp.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
    $g.DrawLines($sp, $pts)
    $sp.Dispose()
  }
  'whistle' {
    $p = New-RoundedPath ($mx + 20) ($my + 34) 56 28 8
    $g.FillPath($creamBrush, $p); $p.Dispose()
    $g.FillEllipse($creamBrush, $mx + 60, $my + 62, 12, 12)
  }
}

$inkBrush = New-Object System.Drawing.SolidBrush $ink
$tealBrush = New-Object System.Drawing.SolidBrush $teal
$mutedBrush = New-Object System.Drawing.SolidBrush $muted

$nameFont = New-Object System.Drawing.Font 'Segoe UI', 30, ([System.Drawing.FontStyle]::Bold), ([System.Drawing.GraphicsUnit]::Pixel)
$g.DrawString($Name, $nameFont, $inkBrush, 220, 122)
$nameFont.Dispose()

$headFont = New-Object System.Drawing.Font 'Segoe UI', 54, ([System.Drawing.FontStyle]::Bold), ([System.Drawing.GraphicsUnit]::Pixel)
$g.DrawString($Headline, $headFont, $inkBrush, 96, 268)
$headFont.Dispose()

$accent = New-Object System.Drawing.Pen $teal, 8
$accent.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
$accent.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
$g.DrawLine($accent, 100, 360, 196, 360)
$accent.Dispose()

$subFont = New-Object System.Drawing.Font 'Segoe UI', 26, ([System.Drawing.FontStyle]::Regular), ([System.Drawing.GraphicsUnit]::Pixel)
$g.DrawString($Sub, $subFont, $mutedBrush, 100, 396)
$subFont.Dispose()

$footFont = New-Object System.Drawing.Font 'Segoe UI', 19, ([System.Drawing.FontStyle]::Regular), ([System.Drawing.GraphicsUnit]::Pixel)
$g.DrawString('chaoscodify.github.io  ·  free and open source  ·  no telemetry', $footFont, $tealBrush, 100, 520)
$footFont.Dispose()

$g.Dispose()
$dir = Split-Path -Parent $Out
if ($dir -and -not (Test-Path $dir)) { New-Item -ItemType Directory -Force -Path $dir | Out-Null }
$bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()
Write-Output ("wrote " + $Out)
