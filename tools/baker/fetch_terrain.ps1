<#
Downloads the elevation data for the game's world and bakes it into
tools/baker/data/today.heights. Only needed to change the area or how it is
baked: the finished file is part of the repository. `baker evolve` turns it into
the land of the game.

    powershell -ExecutionPolicy Bypass -File tools/baker/fetch_terrain.ps1

The data is lidar: a plane measured the bare ground through the trees with a
laser, about every metre. It comes from the Oregon Department of Geology and
Mineral Industries (DOGAMI), who ask for credit. West and North are the world's
north-west corner in metres, in UTM zone 10N (NAD83). The world is 15,104 m
wide.
#>
param([int]$West = 558248, [int]$North = 4984520)
$ErrorActionPreference = "Stop"
$root = (Resolve-Path "$PSScriptRoot/../..").Path

# Heights 4 m apart, with 32 m extra on every side. Each one is the middle of a
# pixel, so the picture is half a pixel larger.
$extra = 32 + 2
$pixels = (15104 + 2 * $extra) / 4
$service = "https://gis.dogami.oregon.gov/arcgis/rest/services/lidar/DIGITAL_TERRAIN_MODEL_MOSAIC/ImageServer/exportImage"
New-Item -ItemType Directory -Force "$root/target", "$root/tools/baker/data" | Out-Null
$raw = "$root/target/old_cascades.bsq"
[Net.ServicePointManager]::SecurityProtocol = "Tls12"

# The server can't make the whole picture at once, so it comes in strips as wide
# as the world. Each strip is its heights, then one bit per height that says
# whether there is data. A multiple of 8 rows keeps those bits in whole bytes,
# so that the strips can be joined end to end.
$heights = New-Object IO.MemoryStream
$has_data = New-Object IO.MemoryStream
$client = New-Object Net.WebClient
for ($row = 0; $row -lt $pixels; $row += 256) {
    $rows = [Math]::Min(256, $pixels - $row)
    $top = $North + $extra - $row * 4
    $box = ($West - $extra), ($top - $rows * 4), ($West + 15104 + $extra), $top
    $strip = $client.DownloadData($service +
        "?bbox=$($box -join ',')&bboxSR=26910&imageSR=26910&size=$pixels,$rows" +
        "&format=bsq&pixelType=F32&interpolation=RSP_BilinearInterpolation&f=image")
    $count = $pixels * $rows
    if ($strip.Length -ne $count * 4 + [Math]::Ceiling($count / 8)) { throw "row $row came back incomplete" }
    $heights.Write($strip, 0, $count * 4)
    $has_data.Write($strip, $count * 4, $strip.Length - $count * 4)
    Write-Host "$($row + $rows) of $pixels rows"
}
$file = [IO.File]::Create($raw)
$heights.WriteTo($file)
$has_data.WriteTo($file)
$file.Close()

# The lidar's heights are in feet.
cargo run --release -p baker --manifest-path "$root/Cargo.toml" -- terrain $raw "$root/tools/baker/data/today.heights" 0.3048
if ($LASTEXITCODE) { throw "baking failed" }
