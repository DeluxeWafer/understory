# Glossary

Terms are added the first time they come up in a change.

- **Binary crate:** a crate that compiles to a program you can run. It starts at `fn main()` in `src/main.rs`.
- **Cargo:** Rust's build tool. It compiles code, runs tests and fetches dependencies.
- **Crate:** the unit Rust compiles at one time, either a library or a program.
- **Library crate:** a crate that other crates use. It can't be run by itself. Its code starts in `src/lib.rs`.
- **Lock file (`Cargo.lock`):** the record of the exact version of every dependency, so all machines build the same thing.
- **Package:** a folder with a `Cargo.toml` that describes one or more crates. Here each package holds exactly one crate, so the two words are used interchangeably.
- **Unit test:** a small function marked `#[test]` that checks one piece of code. `cargo test` runs them all.
- **Workspace:** a group of packages that share one lock file, one build folder and common settings.
