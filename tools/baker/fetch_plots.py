"""Takes the real vegetation plots inside the game's map out of a Forest Service data set.

    python tools/baker/fetch_plots.py C:/dev/RDS-2024-0035/Data/CSV

It writes tools/baker/data/plots.txt. Only needed to change the area: the finished file is
part of the repository. Its lines are either a plot, as "plot <number> <x> <z>" in metres
from the map's north-west corner, or a plant in the plot above, as "<code> <percent of the
ground it covers> <scientific name>". 0 percent means that there was very little of it.

The data has to be downloaded by hand, from https://doi.org/10.2737/RDS-2024-0035:
Hochhalter, P. A., Simpson, M. 2024. Standardized vegetation cover data from mature forests
on federal lands of Washington, Oregon, and California. Forest Service Research Data Archive.
"""

import csv
import math
import pathlib
import sys

# The world's north-west corner in UTM zone 10N and its width, as in fetch_terrain.ps1.
WEST, NORTH, WIDTH = 558248, 4984520, 15104
# Plots closer to the edge than this have no land around them to compare with.
EDGE = 100


def utm(latitude, longitude):
    """Metres east and north in UTM zone 10N."""
    size, flattening, scale = 6378137.0, 1 / 298.257222101, 0.9996
    e = flattening * (2 - flattening)
    e1 = e / (1 - e)
    lat = math.radians(latitude)
    n = size / math.sqrt(1 - e * math.sin(lat) ** 2)
    t, c = math.tan(lat) ** 2, e1 * math.cos(lat) ** 2
    a = math.radians(longitude + 123) * math.cos(lat)
    along = size * (
        (1 - e / 4 - 3 * e**2 / 64 - 5 * e**3 / 256) * lat
        - (3 * e / 8 + 3 * e**2 / 32 + 45 * e**3 / 1024) * math.sin(2 * lat)
        + (15 * e**2 / 256 + 45 * e**3 / 1024) * math.sin(4 * lat)
        - 35 * e**3 / 3072 * math.sin(6 * lat)
    )
    east = a + (1 - t + c) * a**3 / 6 + (5 - 18 * t + t * t + 72 * c - 58 * e1) * a**5 / 120
    north = a * a / 2 + (5 - t + 9 * c + 4 * c * c) * a**4 / 24
    north += (61 - 58 * t + t * t + 600 * c - 330 * e1) * a**6 / 720
    return 500000 + scale * n * east, scale * (along + n * math.tan(lat) * north)


folder = pathlib.Path(sys.argv[1])
plots = {}
with open(folder / "PlotCoordinates.csv", encoding="utf-8") as file:
    for row in csv.DictReader(file):
        east, north = utm(float(row["LAT"]), float(row["LON"]))
        x, z = round(east - WEST), round(NORTH - north)
        if all(EDGE <= at <= WIDTH - EDGE for at in (x, z)):
            plots[row["REGIONALID"]] = (x, z, [])
with open(folder / "VegCover.csv", encoding="utf-8", errors="replace") as file:
    for row in csv.DictReader(file):
        if row["REGIONALID"] in plots:
            plant = f"{row['SPPCODE']} {row['COVER']} {row['SCIENTIFIC_NAME']}"
            plots[row["REGIONALID"]][2].append(plant)
lines = []
for number, (x, z, plants) in sorted(plots.items()):
    lines += [f"plot {number} {x} {z}", *sorted(plants)]
target = pathlib.Path(__file__).parent / "data" / "plots.txt"
target.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
print(f"{len(plots)} plots in {target}")
