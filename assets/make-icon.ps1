# Draws this app's icon and writes, next to this script:
#   app.ico              the app icon, multi-size PNG-in-ICO
#   store-logo.png       the Store's 1:1 logo, 1080 px, full-bleed square
#   icon-preview.png     the icon at 256 px, to look at
#   icon-preview-32.png  the icon at 32 px, to check it still reads when small
#   icon-64.rgba         the window icon, read by src/app.rs at compile time
#
#   pwsh -NoProfile -File assets/make-icon.ps1
#
# Owned by Graphics (app-factory). Everything is drawn here: no outside artwork.

Add-Type -AssemblyName System.Drawing

function C([string]$hex) { [System.Drawing.ColorTranslator]::FromHtml($hex) }
function Br([string]$hex) { [System.Drawing.SolidBrush]::new((C $hex)) }
function New-RoundRect([single]$x, [single]$y, [single]$w, [single]$h, [single]$r) {
    $p = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $d = [math]::Min($r * 2, [math]::Min($w, $h))
    $p.AddArc($x, $y, $d, $d, 180, 90)
    $p.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
    $p.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90)
    $p.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
    $p.CloseFigure()
    $p
}
function Fill-Oval($g, [string]$hex, $cx, $cy, $rx, $ry) {
    $b = Br $hex; $g.FillEllipse($b, [single]($cx - $rx), [single]($cy - $ry), [single](2 * $rx), [single](2 * $ry)); $b.Dispose()
}
function Fill-Box($g, [string]$hex, $x, $y, $w, $h, $r) {
    $b = Br $hex; $g.FillPath($b, (New-RoundRect $x $y $w $h $r)); $b.Dispose()
}

# $rounded: an icon for Windows (else the full-bleed Store square).
# $small: 32 px and under, fewer and bigger shapes.
function New-IconBitmap([int]$size, [bool]$rounded, [bool]$small = $false) {
    $bmp = [System.Drawing.Bitmap]::new($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'
    $g.PixelOffsetMode = 'HighQuality'
    $g.Clear([System.Drawing.Color]::Transparent)
    # Everything below is laid out on a 1024 x 1024 board.
    $g.ScaleTransform([single]($size / 1024), [single]($size / 1024))
    Draw-Icon $g $rounded $small
    $g.Dispose()
    $bmp
}

# An amber key cap dropping back into its place on a dark keyboard, marked
# with a "back" arrow: the key you lost, returned.
function Draw-Cap($g, [bool]$small) {
    # Skirt, then the top face, then the arrow.
    Fill-Box $g '#4A2C08' 150 168 724 712 150
    Fill-Box $g '#C9771A' 182 200 660 648 122
    Fill-Box $g '#FFC24D' 232 214 560 512 100
    $w = @(78, 112)[[int]$small]
    $pen = [System.Drawing.Pen]::new((C '#2B1B06'), [single]$w)
    $pen.StartCap = 'Round'; $pen.EndCap = 'Flat'; $pen.LineJoin = 'Round'
    $path = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $path.AddLine(400, 590, 560, 590)
    $path.AddArc(450, 370, 220, 220, 90, -180)
    $path.AddLine(560, 370, 470, 370)
    $g.DrawPath($pen, $path)
    $pen.Dispose()
    $b = Br '#2B1B06'
    $h = @(122, 156)[[int]$small]
    $g.FillPolygon($b, [System.Drawing.PointF[]]@(
        [System.Drawing.PointF]::new(306, 370),
        [System.Drawing.PointF]::new(478, (370 - $h)),
        [System.Drawing.PointF]::new(478, (370 + $h))))
    $b.Dispose()
}

function Draw-Icon($g, [bool]$rounded, [bool]$small) {
    if (-not $rounded) {
        # Store square: the cap among the grey keys of a keyboard.
        $g.Clear((C '#1B1F27'))
        foreach ($k in @(@(-170,-150), @(232,-150), @(634,-150), @(-286,252), @(-170,654), @(232,830), @(634,830), @(918,252), @(918,654))) {
            Fill-Box $g '#2C3240' $k[0] $k[1] 372 372 70
            Fill-Box $g '#3A4152' ($k[0] + 34) ($k[1] + 22) 304 290 52
        }
        Fill-Box $g '#0C0E12' 196 250 632 632 110
        $g.TranslateTransform(512, 488); $g.RotateTransform(-9); $g.ScaleTransform(0.86, 0.86); $g.TranslateTransform(-512, -524)
        Draw-Cap $g $false
        return
    }
    if ($small) {
        $g.TranslateTransform(512, 512); $g.ScaleTransform(1.34, 1.34); $g.TranslateTransform(-512, -524)
        Draw-Cap $g $true
        return
    }
    # The empty socket, and the tilted cap above it.
    Fill-Box $g '#232936' 92 612 840 372 120
    Fill-Box $g '#0C0E12' 188 668 648 236 80
    $g.TranslateTransform(512, 424); $g.RotateTransform(-9); $g.ScaleTransform(1.04, 1.04); $g.TranslateTransform(-512, -524)
    Draw-Cap $g $false
}

function Get-Scaled([int]$size) {
    # Draw large and scale down so small sizes stay smooth.
    $big = New-IconBitmap ([math]::Max($size * 4, 256)) $true ($size -le 32)
    $small = [System.Drawing.Bitmap]::new($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($small)
    $g.InterpolationMode = 'HighQualityBicubic'
    $g.PixelOffsetMode = 'HighQuality'
    $g.DrawImage($big, 0, 0, $size, $size)
    $g.Dispose(); $big.Dispose()
    $small
}

function Get-PngBytes($bmp) {
    $ms = [IO.MemoryStream]::new()
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    , $ms.ToArray()
}

$out = $PSScriptRoot
$png = [System.Drawing.Imaging.ImageFormat]::Png

$logo = New-IconBitmap 1080 $false
$logo.Save((Join-Path $out 'store-logo.png'), $png); $logo.Dispose()
foreach ($preview in @(@(256, 'icon-preview.png'), @(32, 'icon-preview-32.png'))) {
    $bmp = Get-Scaled $preview[0]
    $bmp.Save((Join-Path $out $preview[1]), $png); $bmp.Dispose()
}

# The window's own icon (title bar and taskbar), compiled into the exe as raw
# RGBA: 64 x 64, four bytes a pixel.
$win = Get-Scaled 64
$rgba = [byte[]]::new(64 * 64 * 4)
for ($y = 0; $y -lt 64; $y++) {
    for ($x = 0; $x -lt 64; $x++) {
        $c = $win.GetPixel($x, $y); $i = ($y * 64 + $x) * 4
        $rgba[$i] = $c.R; $rgba[$i + 1] = $c.G; $rgba[$i + 2] = $c.B; $rgba[$i + 3] = $c.A
    }
}
$win.Dispose()
[IO.File]::WriteAllBytes((Join-Path $out 'icon-64.rgba'), $rgba)

$sizes = 16, 20, 24, 32, 40, 48, 64, 128, 256
$images = foreach ($size in $sizes) {
    $bmp = Get-Scaled $size
    $bytes = Get-PngBytes $bmp
    $bmp.Dispose()
    , $bytes
}
$stream = [IO.MemoryStream]::new()
$w = [IO.BinaryWriter]::new($stream)
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
    $dim = if ($sizes[$i] -ge 256) { 0 } else { $sizes[$i] }
    $w.Write([byte]$dim); $w.Write([byte]$dim); $w.Write([byte]0); $w.Write([byte]0)
    $w.Write([uint16]1); $w.Write([uint16]32)
    $w.Write([uint32]$images[$i].Length); $w.Write([uint32]$offset)
    $offset += $images[$i].Length
}
foreach ($bytes in $images) { $w.Write($bytes) }
$w.Flush()
[IO.File]::WriteAllBytes((Join-Path $out 'app.ico'), $stream.ToArray())
Write-Host "Wrote app.ico, store-logo.png, icon-preview.png and icon-preview-32.png to $out"
