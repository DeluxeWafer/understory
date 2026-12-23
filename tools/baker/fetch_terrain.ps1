<#
Downloads the elevation data for the game's world and bakes it into
assets/old_cascades.heights. Only needed to change the area or how it is baked:
the finished file is part of the repository.

    powershell -ExecutionPolicy Bypass -File tools/baker/fetch_terrain.ps1

The data comes from the USGS 3D Elevation Program and is in the public domain.
West and North are the world's north-west corner in metres, in UTM zone 10N
(NAD83). The world is 15,104 m wide.
#>
param([int]$West = 558248, [int]$North = 4984520)
$ErrorActionPreference = "Stop"
$root = (Resolve-Path "$PSScriptRoot/../..").Path

# Heights 8 m apart, with 64 m extra on every side. Each one is the middle of a
# pixel, so the picture is half a pixel larger.
$extra = 64 + 4
$pixels = (15104 + 2 * $extra) / 8
$box = ($West - $extra), ($North - 15104 - $extra), ($West + 15104 + $extra), ($North + $extra)
$url = "https://elevation.nationalmap.gov/arcgis/rest/services/3DEPElevation/ImageServer/exportImage" +
    "?bbox=$($box -join ',')&bboxSR=26910&imageSR=26910&size=$pixels,$pixels" +
    "&format=bsq&pixelType=F32&interpolation=RSP_BilinearInterpolation&f=image"
New-Item -ItemType Directory -Force "$root/target", "$root/assets" | Out-Null
$raw = "$root/target/old_cascades.bsq"
[Net.ServicePointManager]::SecurityProtocol = "Tls12"
Invoke-WebRequest $url -OutFile $raw -UseBasicParsing
cargo run --release -p baker --manifest-path "$root/Cargo.toml" -- terrain $raw "$root/assets/old_cascades.heights"
if ($LASTEXITCODE) { throw "baking failed" }
