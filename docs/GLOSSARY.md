# Glossary

Terms are added the first time they come up in a change.

- **Backend:** the system graphics API that wgpu talks to underneath: DirectX 12 or Vulkan.
- **Binary crate:** a crate that compiles to a program you can run. It starts at `fn main()` in `src/main.rs`.
- **Cargo:** Rust's build tool. It compiles code, runs tests and fetches dependencies.
- **Crate:** the unit Rust compiles at one time, either a library or a program.
- **Event loop:** the loop that waits for messages from the operating system (key pressed, window resized, time to redraw) and hands each one to our code.
- **Library crate:** a crate that other crates use. It can't be run by itself. Its code starts in `src/lib.rs`.
- **Lock file (`Cargo.lock`):** the record of the exact version of every dependency, so all machines build the same thing.
- **Logical and physical pixels:** physical pixels are the real dots on the screen. Logical pixels are multiplied by the display scaling setting, so at 125% a 100-pixel-wide button covers 125 real dots.
- **Package:** a folder with a `Cargo.toml` that describes one or more crates. Here each package holds exactly one crate, so the two words are used interchangeably.
- **Render pass:** a group of drawing work aimed at one set of images. It says what happens to each image at the start (clear it or keep it) and at the end (store it or discard it).
- **sRGB and linear colour:** two ways to number brightness. Linear counts actual light, which lighting maths needs. sRGB is spaced to match how eyes see, which screens and colour pickers use.
- **Surface:** the part of a window the GPU can draw to. It has to be reconfigured whenever the window changes size.
- **Trait:** a list of functions a type promises to provide. Code can then work with any type that keeps the promise, without knowing which one it is.
- **Unit test:** a small function marked `#[test]` that checks one piece of code. `cargo test` runs them all.
- **Validation layer:** an optional developer tool that sits between a program and the graphics driver and reports misuse.
- **Vsync:** waiting for the monitor's next refresh before showing a frame, which prevents tearing and limits the frame rate to the monitor's.
- **Workspace:** a group of packages that share one lock file, one build folder and common settings.
