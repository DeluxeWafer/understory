# Tables for the forest floor

Small tables made from the NEON data of Wind River (WREF) and Abby Road (ABBY), 2016 to 2025. What they mean, and their limits, is in [FLOOR_PLAN.md](../FLOOR_PLAN.md#what-the-neon-data-says). Sources 9 to 11 there have the exact citations, which must go with the data.

| File | One line is | Columns to know |
| --- | --- | --- |
| `ground_cover_plots.csv` | One plot, averaged over all visits | Percent of the ground by what lies on top. `plants` is what hangs over it below 3 m, if plants overlap by chance |
| `ground_cover_squares.csv` | One square of 1 m in one year | The same. Use it for how patchy things are |
| `logs.csv` | One log seen from one line of the survey | `stage` 1 to 5. **Always add up `stands_for_m3_per_ha` or `stands_for_logs_per_ha`,** never count lines: large logs are seen more often. Then divide by the visits to all plots, empty ones too |
| `litterfall_months.csv` | One month at one site | Grams on a square metre, in baskets, averaged over the years |

**Abby Road is managed for timber.** For natural forest use Wind River, or only `evergreenForest` in the column `land`.

The original downloads are in `C:\dev\NEON_*` on Ales's PC (cover, logs, litterfall, density of wood), and the plots of the Forest Service in `C:\dev\RDS-2024-0035`: see [GROUND_PLOTS.md](../GROUND_PLOTS.md). The scripts that made the tables are in `C:\dev\understory-handoff\kept\neon-scripts`. To make them again: `python -I export.py <folder of the scripts> <output folder>`.
