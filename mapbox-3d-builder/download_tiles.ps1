# Download Mapbox Vector Tiles for Dar es Salaam
# Usage: .\download_tiles.ps1 "YOUR_MAPBOX_TOKEN"

param(
    [Parameter(Mandatory=$true)]
    [string]$Token
)

$BaseUrl = "https://api.mapbox.com/v4/mapbox.mapbox-streets-v8"
$ModelsDir = Join-Path $PSScriptRoot "models"
$Zoom = 15

# Dar es Salaam center tile
$CenterX = 19952
$CenterY = 17003
$Radius = 2

Write-Host "Downloading tiles for Dar es Salaam at zoom $Zoom" -ForegroundColor Cyan
Write-Host "Tile range: x=$($CenterX-$Radius)..$($CenterX+$Radius), y=$($CenterY-$Radius)..$($CenterY+$Radius)"
Write-Host ""

$total = 0
for ($dx = -$Radius; $dx -le $Radius; $dx++) {
    for ($dy = -$Radius; $dy -le $Radius; $dy++) {
        $x = $CenterX + $dx
        $y = $CenterY + $dy
        $url = "$BaseUrl/$Zoom/$x/$y.mvt?access_token=$Token"
        $outFile = Join-Path $ModelsDir "tile_${Zoom}_${x}_${y}.mvt"
        
        try {
            $response = Invoke-WebRequest -Uri $url -OutFile $outFile -ErrorAction Stop
            $size = (Get-Item $outFile).Length
            Write-Host "  OK  $Zoom/$x/$y  ($size bytes)" -ForegroundColor Green
            $total++
        } catch {
            Write-Host "  ERR  $Zoom/$x/$y  $($_.Exception.Message)" -ForegroundColor Red
        }
    }
}

Write-Host ""
Write-Host "Downloaded $total tiles to: $ModelsDir" -ForegroundColor Cyan
Write-Host ""
Write-Host "View them online at: https://mapbox.github.io/vts/" -ForegroundColor Yellow
Write-Host "  (Drag-n-drop .mvt files onto the page)" -ForegroundColor Yellow
