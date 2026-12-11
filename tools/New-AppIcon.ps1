# Draw a multi-resolution Windows icon using the built-in System.Drawing library.
param([string]$OutputPath = (Join-Path $PSScriptRoot '..\src-tauri\icons\icon.ico'))

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$sizes = @(16, 24, 32, 48, 64, 128, 256)
$images = foreach ($size in $sizes) {
    $bitmap = [Drawing.Bitmap]::new($size, $size, [Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    $graphics.SmoothingMode = [Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $graphics.ScaleTransform($size / 64.0, $size / 64.0)
    $shape = [Drawing.Drawing2D.GraphicsPath]::new()
    foreach ($arc in @(@(0,0,180), @(42,0,270), @(42,42,0), @(0,42,90))) {
        $shape.AddArc($arc[0], $arc[1], 22, 22, $arc[2], 90)
    }
    $shape.CloseFigure()
    $green = [Drawing.SolidBrush]::new([Drawing.ColorTranslator]::FromHtml('#214D3D'))
    $cream = [Drawing.Pen]::new([Drawing.ColorTranslator]::FromHtml('#FAF6E9'), 4)
    $lime = [Drawing.SolidBrush]::new([Drawing.ColorTranslator]::FromHtml('#D6EC89'))
    $graphics.FillPath($green, $shape)
    $graphics.DrawRectangle($cream, 16, 17, 25, 25)
    $graphics.FillRectangle($lime, 29, 29, 19, 19)
    $png = [IO.MemoryStream]::new()
    $bitmap.Save($png, [Drawing.Imaging.ImageFormat]::Png)
    [pscustomobject]@{ Size = $size; Bytes = $png.ToArray() }
    $png.Dispose()
    $lime.Dispose()
    $cream.Dispose()
    $green.Dispose()
    $shape.Dispose()
    $graphics.Dispose()
    $bitmap.Dispose()
}

$output = [IO.Path]::GetFullPath($OutputPath)
[void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($output))
$stream = [IO.File]::Create($output)
$writer = [IO.BinaryWriter]::new($stream)
try {
    $writer.Write([uint16]0)
    $writer.Write([uint16]1)
    $writer.Write([uint16]$images.Count)
    $offset = 6 + 16 * $images.Count
    foreach ($image in $images) {
        $dimension = [byte]($image.Size % 256)
        $writer.Write([byte[]]@($dimension, $dimension, 0, 0))
        $writer.Write([uint16]1)
        $writer.Write([uint16]32)
        $writer.Write([uint32]$image.Bytes.Length)
        $writer.Write([uint32]$offset)
        $offset += $image.Bytes.Length
    }
    foreach ($image in $images) { $writer.Write([byte[]]$image.Bytes) }
} finally {
    $writer.Dispose()
}
