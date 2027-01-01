# Settings parity test

Lower settings may look simpler. They must not change the game: nobody may see through a bush on "Potato" that hides an animal on "Best", and the forest must not get emptier or darker. This test draws the same views in every setting and compares them.

## Running it

```
powershell -ExecutionPolicy Bypass -File tools/harness/parity_test.ps1
```

or `game.exe --parity-test`. It takes about four minutes on the reference PC. The window stays dark apart from its messages, has to stay visible, and Escape cancels. It needs `floor.trees` and `douglas_firs_twigs.branches` in `assets/experiments`, from the baker.

Beside the program there is then a log, `parity-<date>.txt`, and a folder of the same name with pictures. The program ends with exit code 1 if anything fails.

Run it after every change to trees, plants, shadows, resolutions or settings.

## What it compares

**Nine views**, all near eye level: five of the real forest with stones, logs and plants, and four stands of lab firs. "Best", "Better" and "Potato" only change trees with shared branches: the stands, and the living Douglas-firs of the real forest. The wind stands still.

**The reference** is the best of everything: Best, "Real sun" shadows, smooth edges, 1920 x 1080. Against that, every setting is changed on its own. One of them draws hidden trees and branches too, which must not change anything. There are also three combinations: "Slow" shadows without smooth edges, the usual PC (Better, "Fast" shadows), and a weak PC (Potato, "Slow" shadows, 960 x 600). The last two and the reference are what players get, because the quality chooses the shadows. Not all 72 combinations are drawn. Shadows never move a leaf, and the other settings don't change the light, so together they do what they do alone.

**Noise.** Smooth edges and fading branches differ a little from picture to picture. So every result is the average of 16 pictures, after a warm-up. At the end of every view, the reference is drawn again and compared with itself. If that takes up more than half of a limit, the log says "TOO MUCH NOISE", and the test fails.

## Reading the log

| Column | What it is | Limit | Where the limit is from |
| --- | --- | --- | --- |
| light | How much lighter the picture is on average, from 0 for black to 100 for white (CIE L*) | 2.3 | About the smallest difference people notice, see below |
| light, blocks | 95 of 100 blocks of 16 x 16 pixels differ by less than this | 10, or 15 with other shadows than the reference | 10 is a guess: edges of shade may move a little, but whole patches may not. Ales chose 15 on 2026-12-28, after looking at the shadows |
| colour | The same as light, for red to green and yellow to blue (a* and b*) | 2.3 | As for light |
| contr. | Contrast between light and dark blocks | 20% | Guess |
| cover | How much more of the picture is covered by something closer than 10, 25, 50 and 100 m | 5% | Guess |
| cover, blocks | 95 of 100 blocks differ by less than this | 25% | Guess |
| figures | How much more of all imaginary people at those distances is hidden | 5% | Guess |
| out/in | How many people come out of hiding, and how many get hidden | none | The rule itself |
| moved | Pixels whose distance changed by more than a tenth | no limit | Leaves that move by a pixel count here too, but change nothing |

**The imaginary people** are 1.8 m tall and 0.5 m wide. Up to 24 stand side by side on the ground at each distance, and nobody draws them: the test only looks up what is in front of each. Somebody counts as hidden if at least 80% of them is. In a study of people on photos, "over 80% occlusion typically indicates full occlusion" ([Dollár and others, 2009](https://pdollar.github.io/files/papers/DollarCVPR09peds.pdf)). They only count as revealed or newly hidden if at least 10% of them changes, which is a guess. The log says who changed, and by how much.

**2.3 steps** is the usual number for a "just noticeable difference" in this colour space ([Colour library](https://colour.readthedocs.io/en/latest/generated/colour.difference.JND_CIE1976.html)). Some people [say](https://en.wikipedia.org/wiki/Talk:Color_difference) that the study behind it is misread. It is for two patches side by side. Nobody sees two settings that way, so it is a strict limit.

**Never loosen a limit because something fails.** The guesses may change if Ales finds that a limit doesn't fit what one sees.

**Pictures:** `view-1.png` to `view-9.png` show the reference. `worst-<setting>.png` is the view in which a setting that failed is furthest off. Above are the reference and the setting, with yellow frames around people who changed. Below on the left is cover, on the right light. Red is less than in the reference and blue more, and full colour means that a block is at its limit.

## First results, 2026-12-26

RX 6600 XT, 98 comparisons, 20 fail. The noise is about 2% of a limit at most.

- **Detail** (Better, Potato): passes everywhere. Potato changes 95 of 100 blocks by at most 12% of cover, of 25.
- **No shadows** fails in all nine views. The forest is up to 24 steps lighter, of 2.3, and in six views loses about half of its contrast.
- **Fast and Slow shadows** pass on average, within 1.4 steps. In two views, "Beside a big trunk" and "On a slope", patches of light differ too much: 13 to 14 steps, of 10. "Real sun" blurs small patches of light that the others show, and sharp shade is in other places.
- **Sharp and Soft shadows** pass everywhere.
- **Smooth edges off** passes everywhere. With Slow shadows it fails where those do alone.
- **960 x 600** hides one more person: beside the stream, 72 to 74% of somebody at 50 m is hidden in the reference, and 94% at 960 x 600. Trunks at that distance stand a few pixels further to the side. The likely reason, not checked: with fewer pixels, trees change to pictures closer to the camera, and those don't fit the models exactly.
- **The weak PC** adds both up: it fails in four of nine views, the three above and "Low forest". There, patches of light differ by 13 steps, while Slow shadows alone stay just below 10.

**With the sky as a source of light** (`feat/sky-light`, the same day): 14 fail, 17 just before it. Light in the shade makes the settings more alike: "Slow" and "Fast" shadows now differ by 11 to 12 steps in the one view where they fail, instead of 13 to 14.

**Does it notice missing cover?** As a trial, one setting left out all stones, logs and plants. 48 people came out of hiding in the five views of the real forest, and every one of those views failed. So the checkbox "Stones, logs and plants" can never become a setting for weak PCs.

## What it can't tell

- Whether an animal stands out: that depends on its colours and on how it moves. There are none yet. Once there are, they should be drawn in these views.
- Anything that moves: wind, fading branches, and smooth edges behind a moving camera.
- Other times of day and weather, also mist.
- At 100 m, the forest hides nearly everybody in every setting, so those columns say little.

**With exposure and the new light** (`feat/daylight`, 2026-12-28): 30 of 108 fail, 16 just before it. Who is hidden changes in five comparisons, as before. What is new is light: "Slow" and "Fast" shadows and the weak PC now fail in up to six of nine views. In the worst one, "On a slope", blocks differ by 20 to 21 steps, of 10. Their sun patches lie as they did, but the picture is bright enough now to see it. The way to better numbers is to bring those shadows closer to "Real sun", not other limits.

**With 1024 pixels and all strengths at 1** (the same day): 32 of 108 fail. The two new ones are "Slow" shadows. Shade is darker, so sun patches in other places count more: up to 29 steps.

**With twigs in "Slow" and "Fast" shadows** (`feat/shadow-parity`, the same day): 17 of 126 fail. Both pass all nine views; the worst blocks differ by 9.2 steps with "Slow" and 7.6 with "Fast", of 10. The sentence above, that their sun patches lie as they did, missed the reason: the simpler meshes of young trees let the sun through in other places. What still fails: nine times "No shadows", once each "Better", "Potato" and "usual PC" (all three hide the same person beside the big trunk), once 960 x 600, and four times the weak PC, by up to 12.1 steps. Most of that comes from its 960 x 600 pixels and from Potato, because "Slow" alone passes there.

**With 15 steps for other shadows** (the same day): 15 of 126 fail. Nine are "No shadows". The other six are single people who come out of hiding or get hidden: beside the big trunk with "Better", "Potato", the usual and the weak PC, and on the slope with 960 x 600 and the weak PC.

**With Ales's twig on the western hemlocks** (the same day): 17 of 126 fail. Two are new. In "Low forest", one more person comes out of hiding or gets hidden with the usual PC. At 960 x 600 beside a stream, the light of blocks differs by 10.4 of 10 steps: fine twigs get blurrier there than the broad old ones did. No limit was changed.

**With fuller cards of whole hemlock branches** (`fix/fuller-branch-cards`, 2026-12-29): 15 of 126 fail, as before the new hemlocks. Both new misses are gone.

**With pictures sooner for weak PCs** (`feat/deck-pictures`, 2026-12-29): 15 of 126 fail, the same ones as before. Trees with shared branches become pictures sooner with fewer than 1080 rows, and "Slow" shadows have pictures of trees in their second map. How much sooner was chosen with this test: following the number of rows completely gave 20 misses, and about half of the way 17. The new ones were trees hiding one or two people, and light in blocks just above its limit. No limit was changed.

**One comparison is right at its limit** (`feat/skip-indirect-check`, 2026-12-29): among the lab firs of all sizes, light in blocks differs by 15.0 of 15 steps on the weak PC. It was 9.6 before "Slow" shadows got pictures of trees in their second map. Noise decides whether it passes, so the same program fails 15 or 16 of 126. No limit was changed.

**Without needles on the ground** (`feat/no-needles`, 2026-12-29): 16 of 126 fail. One is new and right at its limit: beside a stream, light in blocks at 960 x 600 differs by 10.0 of 10 steps. It was 10.0 before too, and just passed. With soil in its old, lighter colour there were four new ones, because every edge of shade stood out more. So the soil is now as bright as the needles were. No limit was changed.

**With plants refitted to wet and dry ground** (`feat/floor-conditions`, 2026-12-31, with `--lab-ground`): 14 of 126 fail, and 10 with the version before, run the same evening. The four new ones are one and the same person, 10 m away beside a stream, with "Better", "Potato", the usual and the weak PC: 84% hidden with "Best", and 70 to 71% with the others. The line is at 80%. The cause is older: at 10 m in this view, plants hid 3.4 points less with "Better" than with "Best" before, and 2.8 now. Different plants stand there now, and one person ended up across the line. Which model hides less wasn't looked into. No limit was changed.

**With litter from fall and rot** (`feat/litter-fall-and-rot`, 2026-12-31, with `--lab-ground`): 15 of 126 fail, the 14 above and a new one. One person 10 m away beside a big trunk is 67% hidden with "Best" and 80%, right at the line, with the weak PC. With other litter, other sticks lie there. Which of them hides more wasn't looked into. No limit was changed.

**With moss** (`feat/floor-moss`, 2026-12-31, with `--lab-ground`): 14 of 126 fail: nine times "No shadows", once 960 x 600 (light in blocks beside a stream, 10.2 of 10 steps), and one person with "Better", "Potato", the usual and the weak PC. The version before failed 15 that evening. No limit was changed.

**With darker plants, water and trunk feet** (`feat/floor-colours-and-trunk-moss`, 2026-12-31, with `--lab-ground`): 13 of 126 fail: nine times "No shadows", and the same one person with "Better", "Potato", the usual and the weak PC. Light in blocks at 960 x 600 passes again. No limit was changed.
