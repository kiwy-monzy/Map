
# Generates map_assets/sprites/default/sprite.png|json (+@2x) with simple
# transport icons: airport, seaport, ship, railway, ferry.
Add-Type -AssemblyName System.Drawing

$outDir = Join-Path $PSScriptRoot "..\map_assets\sprites\default"
New-Item -ItemType Directory -Force $outDir | Out-Null

$icons = @("airport", "seaport", "ship", "railway", "ferry")
$cell2x = 64   # icon size at @2x

function Draw-Icon([System.Drawing.Graphics]$g, [string]$name, [int]$ox, [int]$s) {
    # s = cell size; all shapes are drawn in a 0..1 unit space then scaled.
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    function P([double]$x, [double]$y) {
        New-Object System.Drawing.PointF (($ox + $x * $s), ($y * $s))
    }
    $navy   = [System.Drawing.Color]::FromArgb(255, 21, 60, 110)
    $blue   = [System.Drawing.Color]::FromArgb(255, 0, 110, 182)
    $red    = [System.Drawing.Color]::FromArgb(255, 190, 48, 44)
    $dark   = [System.Drawing.Color]::FromArgb(255, 40, 44, 52)
    $white  = [System.Drawing.Color]::FromArgb(255, 209, 213, 219)

    switch ($name) {
        "airport" {
            $b = New-Object System.Drawing.SolidBrush $navy
            # fuselage
            $g.FillPolygon($b, @( (P 0.5 0.05), (P 0.58 0.35), (P 0.58 0.75), (P 0.5 0.95), (P 0.42 0.75), (P 0.42 0.35) ))
            # wings
            $g.FillPolygon($b, @( (P 0.05 0.45), (P 0.95 0.45), (P 0.95 0.58), (P 0.5 0.5), (P 0.05 0.58) ))
            # tail
            $g.FillPolygon($b, @( (P 0.3 0.82), (P 0.7 0.82), (P 0.5 0.95) ))
            $b.Dispose()
        }
        "seaport" {
            $b = New-Object System.Drawing.SolidBrush $blue
            $pen = New-Object System.Drawing.Pen $blue, ([float]($s * 0.1))
            $pen.StartCap = "Round"; $pen.EndCap = "Round"
            # anchor ring
            $g.DrawEllipse($pen, [float]($ox + 0.42*$s), [float](0.05*$s), [float](0.16*$s), [float](0.16*$s))
            # shank
            $g.DrawLine($pen, (P 0.5 0.22), (P 0.5 0.8))
            # crossbar
            $g.DrawLine($pen, (P 0.3 0.35), (P 0.7 0.35))
            # flukes (arc approximated with lines)
            $g.DrawArc($pen, [float]($ox + 0.15*$s), [float](0.45*$s), [float](0.7*$s), [float](0.7*$s), 200, 140)
            $pen.Dispose(); $b.Dispose()
        }
        "ship" {
            $b = New-Object System.Drawing.SolidBrush $red
            # hull
            $g.FillPolygon($b, @( (P 0.05 0.6), (P 0.95 0.6), (P 0.8 0.9), (P 0.2 0.9) ))
            $b.Dispose()
            $b2 = New-Object System.Drawing.SolidBrush $white
            # superstructure
            $g.FillRectangle($b2, [float]($ox + 0.3*$s), [float](0.38*$s), [float](0.4*$s), [float](0.2*$s))
            $b2.Dispose()
            $b3 = New-Object System.Drawing.SolidBrush $dark
            # funnel
            $g.FillRectangle($b3, [float]($ox + 0.45*$s), [float](0.15*$s), [float](0.12*$s), [float](0.22*$s))
            $b3.Dispose()
        }
        "railway" {
            $b = New-Object System.Drawing.SolidBrush $dark
            # loco body
            $path = New-Object System.Drawing.Drawing2D.GraphicsPath
            $path.AddRectangle((New-Object System.Drawing.RectangleF ([float]($ox + 0.2*$s)), ([float](0.1*$s)), ([float](0.6*$s)), ([float](0.6*$s))))
            $g.FillPath($b, $path)
            $path.Dispose(); $b.Dispose()
            $b2 = New-Object System.Drawing.SolidBrush $white
            # windows
            $g.FillRectangle($b2, [float]($ox + 0.28*$s), [float](0.18*$s), [float](0.18*$s), [float](0.18*$s))
            $g.FillRectangle($b2, [float]($ox + 0.54*$s), [float](0.18*$s), [float](0.18*$s), [float](0.18*$s))
            $b2.Dispose()
            $b3 = New-Object System.Drawing.SolidBrush $dark
            # wheels
            $g.FillEllipse($b3, [float]($ox + 0.22*$s), [float](0.72*$s), [float](0.18*$s), [float](0.18*$s))
            $g.FillEllipse($b3, [float]($ox + 0.6*$s),  [float](0.72*$s), [float](0.18*$s), [float](0.18*$s))
            $b3.Dispose()
        }
        "ferry" {
            $b = New-Object System.Drawing.SolidBrush $blue
            # hull
            $g.FillPolygon($b, @( (P 0.05 0.65), (P 0.95 0.65), (P 0.78 0.9), (P 0.22 0.9) ))
            $b.Dispose()
            $b2 = New-Object System.Drawing.SolidBrush $white
            # cabin deck
            $g.FillRectangle($b2, [float]($ox + 0.22*$s), [float](0.42*$s), [float](0.56*$s), [float](0.2*$s))
            $b2.Dispose()
            $b3 = New-Object System.Drawing.SolidBrush $blue
            # bridge
            $g.FillRectangle($b3, [float]($ox + 0.36*$s), [float](0.22*$s), [float](0.28*$s), [float](0.18*$s))
            $b3.Dispose()
        }
    }
}

function Make-Sheet([int]$cell, [string]$pngPath, [string]$jsonPath, [int]$ratio) {
    $w = $cell * $icons.Count
    $bmp = New-Object System.Drawing.Bitmap ($w, $cell)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.Clear([System.Drawing.Color]::Transparent)
    for ($i = 0; $i -lt $icons.Count; $i++) {
        Draw-Icon $g $icons[$i] ($i * $cell) $cell
    }
    $g.Dispose()
    $bmp.Save($pngPath, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()

    $entries = [ordered]@{}
    for ($i = 0; $i -lt $icons.Count; $i++) {
        $entries[$icons[$i]] = [ordered]@{
            x = $i * $cell; y = 0; width = $cell; height = $cell; pixelRatio = $ratio
        }
    }
    $entries | ConvertTo-Json | Out-File -Encoding ascii $jsonPath
}

Make-Sheet 32 (Join-Path $outDir "sprite.png") (Join-Path $outDir "sprite.json") 1
Make-Sheet $cell2x (Join-Path $outDir "sprite@2x.png") (Join-Path $outDir "sprite@2x.json") 2
Write-Output "Sprites written to $outDir"
