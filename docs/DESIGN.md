# Getting thrown into a Time Pod and Made to do Environmental Science in the Far Future simulator engine and game: roadmap, features and budgets

Dec 20, 2026 · @Ales Ball

## Assumptions and scope

This plan covers a custom engine and the full game, built as a solo project where Claude writes the code and Ales directs, tests and measures. At about 10 hours a week, the full plan takes roughly 2.5 to 4.5 years, with a go/no-go decision about 6 months in.

Assumptions to confirm or correct (each changes the plan):

- **Roles:** Claude writes nearly all code through Claude Code. Ales sets targets, runs builds, captures profiles and makes the design calls.
- **Platforms:** PC first (Windows), with Steam Deck as the minimum target device. Consoles are out of scope, since dev kits require a registered studio and usually a publisher.
- **Performance floor:** PS4-class hardware. The Steam Deck has a GPU of similar power and can be bought, so it stands in for the floor.
- **Time:** about 10 hours a week on average, out of roughly 26 free hours (2 per weekday, 8 per weekend day) shared with other projects.
- **Release:** a personal project first. A Steam release happens only if the game turns out playable, so P7 is optional.
- **“Budget”** means three things here: performance (milliseconds and memory), time (hours) and money.
- **Title:** *Nurse Log* is a placeholder; the final title is a long-term decision.

## Vision summary

*Nurse Log* is an observation-driven survival game set in a Pacific Northwest temperate rainforest, 300,000 years after humans left. Every player explores the same map, based on the real Old Cascades around Bagby Hot Springs, Oregon. A disease drove people off the surface, and 10,000 of them were frozen in vaults for a restart planned for 1,000 years later. The player is a maintenance tech, woken long after every scout has died, and the last person alive in their vault. They must survive, learn the evolved ecosystem (larger elk, toxic and bioluminescent species, rewilded domestic animals) partly from archives the scouts left, and find a vault whose sleepers are still alive.

The story and gameplay decisions are in `docs/STORY.md`, each marked Decided, Leaning, Suggested or Open. Where this file and `STORY.md` disagree about the story, disease, scouts, pods or skills, `STORY.md` wins.

Key design elements carried over from earlier sessions:

- A knowledge system in tiers: core facts, optional depth, time-compressed facts and unreliable notes left by earlier scouts.
- Physical archives (fired-clay tablets, micro-etched plates) that the player reads with real techniques such as raking light, wetting and rubbings.
- A recurring archaeologist scout whose journals survived, but whose ecological judgment was fatally wrong.

### Engineering pillars

1. **Generate, don’t store.** The land starts from a 1.8 MB file of real heights. Everything else on it is generated, always the same way; only player changes are saved.
2. **Every system has a budget.** Frame time and memory caps are set before features, and every build is measured against them.
3. **Simulate in tiers.** Full detail near the player, then reduced detail, then population numbers far away.
4. **Same game at every setting.** Low settings cut decoration, never sight lines or anything the player needs for observation or stealth.
5. **Deterministic.** Every machine makes exactly the same world.

### The place

- **Where:** a 15.1 km square of the Old Cascades, about 75 km south-east of Portland. North-west corner at 558,248 m east, 4,984,520 m north in UTM zone 10N. Heights run from about 520 to 1680 m.
- **Why there:** old, stable volcanic rock with hot springs for geothermal power, south of the ice age ice sheet.
- **Climate:** like today, with snow on the peaks in winter and spring.
- **Vaults:** there is always one viable vault to find. The dead ones matter to the story: each is either mostly a nothing burger or critically important, and some have collapsed. The land is the same for everyone, but the vaults may vary between games (not yet decided how). Equipment repair is a small part. Suggested by Claude, not yet decided: the storage vault at "Vault site 1", safe from landslides and ice, and its power station at Bagby Hot Springs, which is on landslide ground.
- **Data:** lidar heights and the geological map (OGDC-8) from the Oregon Department of Geology and Mineral Industries (DOGAMI; they ask for credit). `baker evolve` wears that land down for 300,000 years, with uplift, rivers, soil creep and landslides.

## Target hardware and performance budget

The game must hold 30 fps at 800p on a Steam Deck and 60 fps at 1080p on an RX 6600 XT. Every system below gets a fixed share of the frame and of memory, and a build that breaks a share gets fixed before new features go in. Hardware figures are approximate, from memory.

### Hardware tiers

| Tier | Test device | GPU (approx.) | Resolution and frame rate | Frame time |
| --- | --- | --- | --- | --- |
| Floor | Steam Deck | \~1.6 TFLOPS, 16 GB shared memory | 1280×800 output, rendered near 960×600 and upscaled; 30 fps | 33.3 ms |
| Reference | Ales’s PC: Ryzen 7 5800X3D, RX 6600 XT 8 GB, 32 GB RAM | \~10.6 TFLOPS | 1920×1080, 60 fps | 16.6 ms |
| High | Any newer GPU | — | 1440p, 60–120 fps | 8.3–16.6 ms |

### GPU frame budget

| System | Floor (ms) | Reference (ms) |
| --- | --- | --- |
| Culling and indirect-draw setup | 1.0 | 0.5 |
| Terrain | 2.0 | 1.0 |
| Trees and foliage | 8.0 | 4.0 |
| Shadows | 5.0 | 2.5 |
| Lighting, sky, fog | 4.0 | 2.0 |
| Wildlife and characters | 2.0 | 1.0 |
| Water and particles | 2.0 | 1.0 |
| Post-processing and upscaling | 3.5 | 1.5 |
| UI | 0.5 | 0.3 |
| Reserve | 5.3 | 2.8 |
| **Total** | **33.3** | **16.6** |

### CPU budget (critical path, reference PC at 60 fps)

| System | ms per frame | Notes |
| --- | --- | --- |
| Input and game logic | 1.0 |  |
| Physics | 2.0 | Fixed timestep, independent of frame rate |
| Wildlife AI, full-detail tier | 2.5 | Animals near the player |
| Ecology and population simulation | 1.0 | Spread across frames |
| Animation | 1.5 |  |
| Render preparation and submission | 1.0 | Small, because culling runs on the GPU |
| Audio | 0.5 |  |
| Reserve | 7.1 |  |
| **Total** | **16.6** |  |

Terrain generation and streaming run on background threads (at most 2 cores) and stay off the critical path. The Deck’s CPU is about half as fast, but its 33.3 ms frame leaves room for the same work.

### Memory budget

| Pool | Floor | Reference |
| --- | --- | --- |
| **VRAM total** | **2.0 GB** | **6.0 GB** (of 8) |
| Terrain and ground textures (virtual texture cache) | 384 MB | 1.0 GB |
| Vegetation meshes and texture atlases | 384 MB | 1.2 GB |
| Impostor atlases | 128 MB | 512 MB |
| Wildlife meshes and textures | 192 MB | 512 MB |
| Shadow maps | 128 MB | 512 MB |
| Render targets | 256 MB | 768 MB |
| Instance and culling buffers | 128 MB | 256 MB |
| Light probes and volumes | 64 MB | 256 MB |
| VRAM reserve | 384 MB | 1.0 GB |
| **System RAM total (game process)** | **4.0 GB** | **8.0 GB** |
| Engine and code | 256 MB | 256 MB |
| Generated world tile cache | 1.5 GB | 4.0 GB |
| Asset staging | 512 MB | 1.0 GB |
| Ecology and simulation state | 256 MB | 512 MB |
| Audio | 256 MB | 512 MB |
| Save change log | 64 MB | 64 MB |
| RAM reserve | 1.2 GB | 1.7 GB |

### Disk, streaming and saves

- **Install size:** at most 6 GB, since the world is generated rather than shipped.
- **Streaming:** at most 50 MB/s sustained, so a SATA SSD or a fast hard drive keeps up.
- **Traversal:** no frame over 1.5× its budget while sprinting through new terrain.
- **Cold load:** under 20 s from a SATA SSD.
- **Saves:** under 1 MB per hour of play, as a sparse list of changes.

## Technology stack and architecture

The engine is written in Rust on wgpu, using proven libraries for everything except the renderer, world generation and simulation, which are where custom work pays off.

| Part | Choice | Why |
| --- | --- | --- |
| Language | Rust | The compiler catches memory and threading bugs before the code runs, which matters when Ales can’t review the code himself |
| Graphics | wgpu (DirectX 12 or Vulkan) | One codebase for Windows and Steam Deck, with compute shaders and indirect drawing |
| Entity storage | bevy\_ecs, used on its own | Mature data-oriented storage without taking on the whole Bevy engine |
| Multithreading | rayon | Spreads work across all cores |
| Window, input, controllers | winit, gilrs | Standard, cross-platform |
| Math | glam | Fast vector math |
| Physics | Rapier | Native Rust physics, supports determinism |
| Audio | kira | Game-oriented audio with spatial sound |
| Debug UI | egui | Quick in-game tuning panels |
| Profiling | Tracy, RenderDoc, Radeon GPU Profiler | CPU timing, frame captures, AMD GPU detail |
| Textures | KTX2 with BC compression | Small on disk and in VRAM |
| Version control | Git, private GitHub repository | History and backups for every change Claude makes |

*Diagram: Each layer depends only on the layers below it (engine scaffolding · frame loop, services, platform, tools)*

Engine scaffolding, one crate per box. Highlighted: the extract step that lets simulation and rendering overlap.\
Game · Scout, ecology rules, hunting, survival, content, UI\
Engine: frame loop · Input · Keys, mouse, pad · Simulate · Fixed 60 Hz tick · Extract · Copy draw data · Render · Nine GPU passes · Repeats every frame\
Engine: services · Jobs · All CPU cores · ECS world · Entity storage · Assets · Hot reload · Profiler · Tracy, budgets · Debug UI · egui panels\
Platform · Window and input · winit, gilrs · GPU device · wgpu on DirectX 12 or Vulkan\
Outside the running game: asset baker (Blender to engine formats) and test harness

Each box is its own crate with its own tests and timing benchmark, so Claude can work on one at a time. The simulation runs on a fixed 60 Hz clock, so physics and ecology behave the same at any frame rate. Extract copies only what the GPU needs, so the next frame’s simulation can run on some cores while the renderer draws the current one. The profiler wraps every stage from the first build.

**Fallback:** if wgpu blocks a technique, only that module moves to raw Vulkan (the ash library). **Alternatives considered:** UE5 is the fastest start, but its foliage path fights a custom level-of-detail ladder and the PS4-class floor. Godot is simpler, but its renderer would need replacing anyway. C++ with Vulkan is the industry standard, but its bugs are harder to catch without reading the code.

## Feature list

The first release needs 38 must-have features; 9 should-haves are added if time allows, and 2 more are deferred. Phases P0–P7 are defined in the roadmap below. The last column names the budget line each feature has to fit inside.

| Feature | Area | Tier | Phase | Draws on budget |
| --- | --- | --- | --- | --- |
| Profiler overlay, Tracy zones, budget alarms | Engine | Must | P0 | — |
| Window, camera, shader hot reload | Engine | Must | P0 | — |
| Job system across all cores | Engine | Must | P1 | CPU |
| Entity storage (ECS) | Engine | Must | P1 | CPU, RAM |
| One fixed map (15 × 15 km) from real elevation data | World | Must | P1 | Background CPU |
| Identical generation on every machine | World | Must | P1 | — |
| Terrain rendering with distance-based detail | Rendering | Must | P1 | GPU terrain |
| Keep watching the slow-frame record in the benchmark log. The rare slow frame (up to 3.9 ms of render prep) also happens without the game, so there is probably nothing in our code to fix | Rendering | Must | P2 | CPU render prep |
| GPU culling and indirect drawing | Rendering | Must | P2 | GPU culling |
| Ground maps, 16 m per patch: rock type, rockiness, wetness, sunlight, soil depth, fertility, night cold and stream speed. Made before any plants are placed | World | Must | P2 | Background CPU, RAM |
| Parametric tree generator (skeleton and sweep) | World | Must | P2 | VRAM vegetation |
| Asset pipeline from Blender: glTF import, automatic LOD and impostor baking | Engine | Must | P2 | VRAM, disk |
| Foliage level-of-detail ladder: mesh, cards, impostors, canopy volume | Rendering | Must | P2 | GPU foliage |
| Shrubs: nested blob up close, four cards far away | Rendering | Should | P2 | GPU foliage |
| Wind animation on the GPU | Rendering | Must | P2 | GPU foliage |
| Tile streaming with background generation | World | Must | P3 | RAM tile cache |
| Saves as a sparse list of changes | World | Must | P3 | RAM, disk |
| Physics: player, props, terrain collision | Simulation | Must | P3 | CPU physics |
| Sun, sky, cached shadow cascades | Rendering | Must | P4 | GPU shadows |
| Light probes and canopy-as-volume lighting | Rendering | Must | P4 | GPU lighting |
| Fog and light shafts | Rendering | Should | P4 | GPU lighting |
| Rain, wetness, fog banks | Rendering | Should | P4 | GPU lighting, particles |
| Streams and rivers, as one network across the whole map | World | Must | P4 | GPU water |
| FSR upscaling | Rendering | Should | P4 | GPU post |
| Wildlife AI in three detail tiers | Simulation | Must | P5 | CPU AI |
| Skeletal animation: blending, foot placement on terrain, procedural secondary motion (breathing, head and ear turns) | Engine | Must | P5 | CPU animation |
| Ecology: populations, food web, seasons | Simulation | Must | P5 | CPU ecology, RAM |
| At least 6 evolved species | Simulation | Must | P5 | VRAM wildlife |
| Spatial audio and forest soundscape | Audio | Must | P5 | CPU audio, RAM |
| First-person scout movement and observation tools | Game | Must | P6 | CPU game logic |
| Knowledge system in tiers | Game | Must | P6 | — |
| Vaults: home vault, dead vaults and one viable vault to find | Game | Must | P6 | VRAM, RAM |
| Orienteering by landmarks, sun, compass and the old site map | Game | Must | P6 | CPU game logic |
| Skills that grow with practice, skill pages and a journal of what the player did | Game | Should | P6 | — |
| "You are here" minimap, only as an easier difficulty option | Game | Should | P6 | GPU UI |
| Archives read with raking light, wetting, rubbings | Game | Should | P6 | GPU lighting |
| Archaeologist scout journals | Game | Should | P6 | — |
| Crafting and shelter, where the player chooses the materials and the place | Game | Must | P6 | CPU game logic |
| Hunting: tracking, shot placement, carcass use | Game | Must | P6 | CPU game logic, CPU AI |
| Combat with predators | Game | Must | P6 | CPU AI, physics |
| Survival needs: hunger, thirst, cold, injury | Game | Must | P6 | CPU game logic |
| Difficulty settings for realistic resource demands | Game | Must | P6 | — |
| First-person hands, tools and weapons | Game | Must | P6 | GPU characters, animation |
| 45-minute days; sleep fast-forward with ecology catch-up | Simulation | Must | P5 | CPU ecology |
| Settings tiers with gameplay parity | Release | Must | P7 | All |
| Settings parity test: fixed viewpoints rendered at every setting, with visible animals, sight lines, brightness and colour compared automatically | Engine | Must | P2, then every phase | — |
| Controller support, Steam Deck Verified | Release | Should | P7 | — |
| Mod support | Release | Could | After release | — |
| Multiplayer | Release | Not in v1 | — | — |

## Building and digging

Talked through on 2026-12-29, for P6. **Nothing is built for it before then.** It fills in "Crafting and shelter" and "Survival needs" in the table above.

**What Ales wants**

- **Effort is the limit,** and not a number of allowed pieces: what one person could really build, with realistic strength, stamina and calories. There is a most that one can eat in a day, and nobody can eat when full.
- **Building takes real time and calories,** unlike in the game Rust.
- **Its form is like in The Forest:** ready-made structures, and larger, modular ones.
- **Axe work is about 40 to 50 times faster than in reality.** That makes up for dragging and placing, which happen in real time.
- **Size:** designed for about two one-room cabins in one area. A palisade is possible. More isn't forbidden, but at the player's own risk.
- **Some digging, but no tunnels,** and nobody cuts into solid rock.

**Suggested by Claude, not decided**

- **Three kinds of shelter:** using what is there (a fallen giant, an overhang, a root plate), small ready-made plans, and modular ones of whole logs. The first two come first, to find out whether hauling is fun.
- **One log is one piece.** Two cabins are about 200 pieces, and a palisade of 20 x 20 m about 400 more.
- **Calories follow the work, not the time played.** Felling a tree costs what the real 5 to 10 minutes would, although it takes seconds. Otherwise the fast axe makes building nearly free.
- **Decay limits the total.** Effort only limits how fast someone builds. If wood rots, repairs limit how much can stand.
- **Digging moves soil, not rock:** level sites, ditches, pits and banks, as deep as the ground maps say the soil is. The ground has one height every 4 m, so dug places need fine patches of their own, of perhaps 25 cm. Fixed spots are enough for roots, clay and fire pits.

**What earlier phases must not block**

1. **Trees can disappear.** Every tree has a fixed place, worked out from the map. Felling needs a list of trees that are gone, for the forest, its shadows and the saved game.
2. **The ground can change in small places.** Whatever needs its height should ask for it, and not keep a copy.
3. **Building pieces get a list of models of their own.** The forest floor has only 84 places, and uses 72.
4. **Buildings have no line in the budget.** Ales decides before P6 where their time comes from. Until then, the reserve shouldn't go to foliage.

## Roadmap

The plan runs in eight phases over roughly 2.5 to 4.5 years. The go/no-go gate comes after P2, about 6 to 11 months in: if the forest renderer can’t hit its budget, the project switches to UE5 or Godot with custom foliage code instead of continuing the custom engine.

*Diagram: The forest renderer decides whether the rest gets built (roadmap · 8 phases, 1 go/no-go gate · durations from the time budget below)*

Eight phases, months at about 10 hours a week, 28 to 53 months in total\
P0 · Toolchain and measurement · 0.5–1 month · Window, camera, profiler overlay, Claude Code workflow\
P1 · Ground · 1.5–3 months · Job system, entity storage, terrain and its rendering\
P2 · Forest renderer · 3.5–7 months · Tree generator, GPU culling, foliage level-of-detail ladder, wind\
Go/no-go: 200k trees within budget on Steam Deck\
P3 · Full world · 3–4.5 months · Streaming, background generation, saves, physics\
P4 · Light and weather · 2.5–4 months · Shadows, light probes, canopy lighting, fog, rain, water\
P5 · Living forest · 4.5–8 months · Ecology, wildlife AI tiers, species, audio\
P6 · The game · 9–19 months · Scout, hunting, combat, survival, knowledge system, archives\
P7 · Release · 3.5–7 months · Settings tiers, Steam Deck support, store page, polish

Each phase ends when its exit test passes on the stated hardware, not when its features exist.

| Phase | Exit test (measured) | Measured on |
| --- | --- | --- |
| P0 Toolchain | Frame-time graph on screen; a RenderDoc capture opens; one small feature built start to finish through Claude Code | Reference PC |
| P1 Ground | Terrain to a 4 km horizon renders in 1.0 ms (reference) and 2.0 ms (Deck); the map has identical heights on two machines | Both |
| P2 Forest renderer | 200,000 trees in view range render in 4.0 ms (reference) and 8.0 ms (Deck); VRAM stays within budget | Both |
| P3 Full world | A 30-minute sprint through new terrain with no frame over 1.5× budget; saves grow under 1 MB per hour | Both |
| P4 Light and weather | The full frame stays in budget at dawn, noon, overcast and rain | Both |
| P5 Living forest | 5,000 simulated animals use at most 3.5 ms of CPU for AI and ecology; populations stay stable over 10 game-years | Reference PC |
| P6 The game | A player new to the project plays 2 hours unguided and can explain one ecological rule they learned | Steam Deck |
| P7 Release | Passes Steam Deck Verified review; no crashes in 20 hours of playtesting | Steam Deck |

## Time and cost budget

The full plan needs about 1,200 to 2,300 hours and roughly $3,700 to $7,000, most of it the Claude subscription. Hours are the scarcer resource: at 10 hours a week that’s 28 to 53 months, and at 15 hours a week it’s 18 to 35 months.

### Hours

| Phase | Hours | Months at 10 h/week |
| --- | --- | --- |
| P0 Toolchain and measurement | 20–40 | 0.5–1 |
| P1 Ground | 60–120 | 1.5–3 |
| P2 Forest renderer | 150–300 | 3.5–7 |
| P3 Full world | 120–200 | 3–4.5 |
| P4 Light and weather | 100–180 | 2.5–4 |
| P5 Living forest | 200–350 | 4.5–8 |
| P6 The game | 400–800 | 9–19 |
| P7 Release | 150–300 | 3.5–7 |
| **Total** | **1,200–2,290** | **28–53** |

These are estimates for directing Claude, testing and measuring, not for writing code by hand. Game design (P6) has the widest range, because finding what’s fun can’t be planned ahead.

### Money

| Item | Cost (USD) | Needed by | Notes |
| --- | --- | --- | --- |
| [Claude Max 5x](https://support.claude.com/en/articles/11049744-how-much-does-the-max-plan-cost) | $100 per month | P0 | $2,800–5,300 over the whole plan; the Pro plan may be enough during design months |
| [Steam Deck OLED 512 GB](https://www.steamdeck.com/en/news?p=4) | $789 new | P1 | Not bought yet: until then, Deck times are estimated from the test laptop. The LCD model is discontinued; a used one costs less |
| [Steam Direct fee](https://partner.steamgames.com/doc/gettingstarted/appfee) | $100 one-time | P7 | Per game |
| Sound and texture libraries | $0–500 (estimate) | P4–P5 | Use free CC0 sources first |
| Playtester gift cards | $0–300 (estimate) | P6–P7 |  |
| Trademark filing | Not looked up | P7 | Optional, only if the name is kept |
| **Total** | **\~$3,700–7,000** |  |  |

No PC upgrade is needed: the RX 6600 XT is the reference machine, and a faster GPU would hide performance problems.

## Art and animation track

Models, textures and animation are Ales’s own hands-on work, about 850 to 2,000 hours on top of the engine plan. Together the two tracks come to roughly 2,000 to 4,300 hours: about 4 to 8 years at 10 hours a week, or 2.5 to 5.5 years at 15.

The goal is motion and surfaces that go unnoticed: no foot sliding, no snapping between animations, no smeared or repeating textures.

| Work | Hours (estimate) | Start | Notes |
| --- | --- | --- | --- |
| Learning Blender modelling, rigging and animation | 150–300 | P1 | Runs alongside engine work |
| Bark, leaf, ground and rock source textures | 140–350 | P2 | Photo-scanned surfaces give realism for the least hand work |
| Evolved species: model, texture, rig, animation set | 360–900 | P3 | 60–150 hours each for 6 species |
| First-person hands, tools and weapons | 120–250 | P4 | The most-seen assets in a first-person game |
| Archives, props, scout gear, stasis pod | 80–200 | P5 |  |
| **Total** | **850–2,000** |  |  |

Three ways to keep the hours down without lowering the bar:

1. **Let code carry the small motions.** Foot placement, breathing, head turns and ear flicks run procedurally on top of a few hand-made cycles per animal, so each species needs fewer keyframed animations.
2. **Start with 4 species instead of 6** for the first playable version, and add the rest later.
3. **Run art in parallel.** Art needs only the asset pipeline from the engine, so species work can start during P3 and be ready when the living forest arrives in P5.

## Risks and kill criteria

The biggest risk is scope, not technology: the ecology simulation and the game design can each absorb unlimited hours. The plan stops or changes course at three defined points.

| Risk | Early warning | Response |
| --- | --- | --- |
| Scope creep | A phase passes 1.5× its high hour estimate | Cut to must-haves only; move the rest to after release |
| Architecture drift in AI-written code | Fixes in one module keep breaking another | Update the design document; refactor before adding features |
| wgpu can’t do a needed technique | A renderer feature has no wgpu path | Move only that module to raw Vulkan |
| Different results on different GPUs | The map has different heights on two machines | Do world generation on the CPU with integer math |
| Steam Deck too slow | Floor numbers miss budget by more than 25% | Lower the floor to 720p with upscaling, or thin decorative foliage |
| Procedural forest looks repetitive | Screenshots from different places look alike | Spend P2 time on variation rules before adding systems |
| Hours run short | Under 5 hours a week for a month | Pause at the end of a phase; each phase leaves a working build |

### Kill and pivot points

1. **After P2:** if the forest renderer misses its Deck budget after 1.5× its hours, switch to UE5 or Godot and reuse the tree generator and design work.
2. **After P5:** if the ecology isn’t interesting to watch, simplify it to scripted behavior before building game systems on it.
3. **During P6:** if two outside playtests in a row find the core loop dull, stop adding content and rework the loop.

## Open questions

Ticked questions are answered. Ales's own words are below the list.

- [x] **Art direction: realistic or stylized?** Realistic.
- [x] **World size: finite or endless?** Finite, 15 × 15 km.
- [x] **Floor device:** Steam Deck at 30 fps.
- [x] **Weekly hours:** About 10.
- [x] **Commercial or personal?** Personal, maybe commercial if it turns out playable.
- [x] **Camera:** First person.
- [x] **Hunting and combat:** In scope.
- [x] **Time scale:** a day lasts about 45 real minutes, and a year has 180 days (Ales, 2026-12-31), both tunable. Seasons are planned, and snow lies. See [FLOOR_PLAN.md](FLOOR_PLAN.md#how-long-is-a-year).
- [ ] **Changing ground:** do heavy use and picking things up change the ground for good? Ales's idea and a way to build it are in [FLOOR_PLAN.md](FLOOR_PLAN.md#ground-that-changes-during-play-aless-idea-not-decided).
- [ ] **Building:** is a shelter a camp that one leaves behind, or a home that one keeps improving? See "Building and digging".
- [ ] **Title:** check *Nurse Log* against Steam and the trademark databases.

\*User input:

Art direction: realistic. Crucial to vision, biggest reason for emphasis on performance.

Finite world size. 15x15km as stretch ceiling?

Steam deck as floor.

10 hours a week pretty realistic, would focus on this instead of idle gaming most likely, so active work such as workbenches would be mostly unaffected.

Personal. Maybe commercial if it’s actually playable.

First person.

Something like 45 minutes days, most likely, with optional sleep fast-forwards.

Hunting, combat, certain survival mechanics in-scope. Might be a good idea to stretch a day out, just to make certain aspects of resource management more relaxed. Realistic resource demands with variable difficulty is my initial go to.

Title: definitely a long term thing.
