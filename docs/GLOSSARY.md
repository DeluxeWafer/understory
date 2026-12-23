# Glossary

Terms are added the first time they come up in a change.

- **Absolute and relative mouse input:** relative input says how far the mouse moved, and absolute input says where the pointer is. Remote desktops send the second kind.
- **Backend:** the system graphics API that wgpu talks to underneath: DirectX 12 or Vulkan.
- **Barrier:** an instruction that makes later GPU work wait until earlier work has finished and its results can be read. Without one, the GPU may run the two at the same time.
- **Binary crate:** a crate that compiles to a program you can run. It starts at `fn main()` in `src/main.rs`.
- **Camera-relative rendering:** giving the GPU positions measured from the camera instead of from the world's origin, so that everything nearby has small, precise numbers.
- **Cargo:** Rust's build tool. It compiles code, runs tests and fetches dependencies.
- **Closure:** a small function written in place, such as `|context| ...`, that can use the variables around it. Handing one to another function says what to do at the right moment.
- **Crate:** the unit Rust compiles at one time, either a library or a program.
- **Depth buffer:** an image that stores how far away each pixel is, so that near things cover far ones whatever order they are drawn in.
- **Event loop:** the loop that waits for messages from the operating system (key pressed, window resized, time to redraw) and hands each one to our code.
- **Feature (Cargo):** an optional part of a crate, switched on when building, for example `--features tracy`. Code for a feature that is off isn't compiled at all.
- **Frame capture:** a recording of everything sent to the GPU for one frame, which RenderDoc can replay step by step.
- **Immediate-mode UI:** a style of user interface, used by egui, where the code describes every panel again each frame. Nothing has to be kept in step with the game's data, because each slider works on it directly.
- **Library crate:** a crate that other crates use. It can't be run by itself. Its code starts in `src/lib.rs`.
- **Lock file (`Cargo.lock`):** the record of the exact version of every dependency, so all machines build the same thing.
- **Logical and physical pixels:** physical pixels are the real dots on the screen. Logical pixels are multiplied by the display scaling setting, so at 125% a 100-pixel-wide button covers 125 real dots.
- **`Option`:** a Rust type for a value that may be missing: `Some(value)` or `None`. The compiler makes the code deal with both.
- **Package:** a folder with a `Cargo.toml` that describes one or more crates. Here each package holds exactly one crate, so the two words are used interchangeably.
- **Render pass:** a group of drawing work aimed at one set of images. It says what happens to each image at the start (clear it or keep it) and at the end (store it or discard it).
- **Reversed depth:** storing 1 for near and 0 for infinitely far, the opposite of the usual order. An f32 is most precise near 0, which is where distant things need it.
- **Ring buffer:** a fixed-size list where the newest entry overwrites the oldest, so it never grows.
- **Shader:** a small program that runs on the GPU, for example once per corner of a shape or once per pixel.
- **sRGB and linear colour:** two ways to number brightness. Linear counts actual light, which lighting maths needs. sRGB is spaced to match how eyes see, which screens and colour pickers use.
- **Surface:** the part of a window the GPU can draw to. It has to be reconfigured whenever the window changes size.
- **Tile:** a 256 x 256 m square of the world. A position is a tile plus an offset inside it.
- **Timestamp query:** a request for the GPU to note its clock at a certain point in its work. Two of them around a render pass give the time it took.
- **Tracy:** a separate program that connects to the running game and shows where each frame's time went.
- **Trait:** a list of functions a type promises to provide. Code can then work with any type that keeps the promise, without knowing which one it is.
- **Unit test:** a small function marked `#[test]` that checks one piece of code. `cargo test` runs them all.
- **Validation layer:** an optional developer tool that sits between a program and the graphics driver and reports misuse.
- **Vsync:** waiting for the monitor's next refresh before showing a frame, which prevents tearing and limits the frame rate to the monitor's.
- **Workspace:** a group of packages that share one lock file, one build folder and common settings.
- **Zone:** a named stretch of code that Tracy shows as a bar on its timeline.
