"""Downloads the geological map of the game's world and bakes it into
tools/baker/data/today.geology. Only needed to change the area or how it is
baked: the finished file is part of the repository. `baker evolve` turns it into
the map of the game. Also makes assets/old_cascades.slides: where there is a
landslide today.

    python -m venv target/geology
    target/geology/Scripts/pip install pyogrio pyproj shapely
    target/geology/Scripts/python tools/baker/fetch_geology.py

The map is OGDC-8, the Oregon Geologic Data Compilation, by the Oregon
Department of Geology and Mineral Industries (DOGAMI), who ask for credit. The
download is 120 MB. This script only cuts out our square and writes it as plain
text; `geology.rs` does the rest, with the heights that fetch_terrain.ps1 made.
"""

import json
import pathlib
import subprocess
import urllib.parse
import urllib.request
import zipfile

import numpy
import pyogrio
import pyproj
import shapely

SOURCE = "https://pubs.oregon.gov/dogami/dds/ogdc/OGDC-8/OGDC8_GIS_bundle_5.15.zip"
# The world's north-west corner in UTM zone 10N (NAD83), and its width. Must
# match fetch_terrain.ps1.
WEST, NORTH, WIDTH = 558_248, 4_984_520, 15_104
OREGON, UTM = 2994, 26910

root = pathlib.Path(__file__).resolve().parents[2]
target = root / "target"
target.mkdir(exist_ok=True)
bundle = target / "ogdc8.zip"
if not bundle.exists():
    unfinished = bundle.with_suffix(".part")
    urllib.request.urlretrieve(SOURCE, unfinished)
    unfinished.rename(bundle)
folder = target / "ogdc8"
if not folder.exists():
    zipfile.ZipFile(bundle).extractall(folder)
database = next(folder.rglob("*.gdb"))

to_utm = pyproj.Transformer.from_crs(OREGON, UTM, always_xy=True)
to_oregon = pyproj.Transformer.from_crs(UTM, OREGON, always_xy=True)


def to_world(points):
    """Centimetres east and south of the world's corner."""
    east, north = to_utm.transform(points[:, 0], points[:, 1])
    return numpy.rint(numpy.column_stack([east - WEST, NORTH - north]) * 100)


box = to_oregon.transform_bounds(WEST, NORTH - WIDTH, WEST + WIDTH, NORTH)
meta, _, shapes, columns = pyogrio.raw.read(
    database, layer="MapUnitPolys", bbox=box, columns=["MapUnitName", "ThematicRockType", "DataSourceID"]
)
columns = dict(zip(meta["fields"], columns))
shapes = shapely.force_2d(shapely.from_wkb(shapes))
square = shapely.box(-10_000, -10_000, WIDTH * 100 + 10_000, WIDTH * 100 + 10_000)



def write_area(lines, first, shape):
    """The outlines of a shape, in the format that geology.rs reads."""
    shape = shapely.make_valid(shape)
    # Twice, because repairing a shape can put groups inside a group.
    for part in shapely.get_parts(shapely.get_parts(shape)):
        if part.geom_type != "Polygon" or not part.intersects(square):
            continue
        lines.append(first)
        for ring in [part.exterior, *part.interiors]:
            points = shapely.get_coordinates(ring).astype(int)
            lines.append(" ".join(f"{x},{z}" for x, z in points))
        lines.append("")


lines = []
for shape, name, kind, survey in zip(
    shapes, columns["MapUnitName"], columns["ThematicRockType"], columns["DataSourceID"]
):
    first = f"{'loose' if kind == 'sediments' else 'solid'} {survey} {name}"
    write_area(lines, first, shapely.transform(shape, to_world))
outlines = target / "old_cascades.outlines"
outlines.write_text("\n".join(lines), encoding="utf-8", newline="\n")
subprocess.run(
    ["cargo", "run", "--release", "-p", "baker", "--manifest-path", root / "Cargo.toml", "--"]
    + ["geology", outlines, root / "tools/baker/data/today.heights"]
    + [root / "tools/baker/data/today.geology"],
    check=True,
)

# Today's landslides, from DOGAMI's landslide database (SLIDO). Some of these
# outlines are very broad: whole hillsides with old slides on them.
SLIDES = "https://gis.dogami.oregon.gov/arcgis/rest/services/Public/SLIDO_Inventory/MapServer/11/query"
lines, offset = [], 0
while True:
    query = {
        "where": "1=1",
        "geometry": f"{WEST},{NORTH - WIDTH},{WEST + WIDTH},{NORTH}",
        "geometryType": "esriGeometryEnvelope",
        "inSR": UTM,
        "outSR": UTM,
        "outFields": "REF_ID_COD",
        "orderByFields": "OBJECTID",
        "resultOffset": offset,
        "resultRecordCount": 200,
        "f": "geojson",
    }
    with urllib.request.urlopen(f"{SLIDES}?{urllib.parse.urlencode(query)}", timeout=120) as page:
        found = json.load(page)["features"]
    for slide in found:
        shape = shapely.from_geojson(json.dumps(slide["geometry"]))
        shape = shapely.transform(
            shape, lambda points: numpy.rint((points - [WEST, NORTH]) * [100, -100])
        )
        write_area(lines, f"loose {slide['properties']['REF_ID_COD']} Slide", shape)
    offset += len(found)
    if len(found) < 200:
        break
print(f"{offset} landslides")
outlines = target / "old_cascades.slides"
outlines.write_text("\n".join(lines), encoding="utf-8", newline="\n")
subprocess.run(
    ["cargo", "run", "--release", "-p", "baker", "--manifest-path", root / "Cargo.toml", "--"]
    + ["slides", outlines, root / "tools/baker/data/today.geology"]
    + [root / "assets/old_cascades.slides"],
    check=True,
)
