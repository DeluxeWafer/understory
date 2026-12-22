# Changelog

Newest entry last. The format is defined in `CLAUDE.md`.

## 2026-12-22: Cargo workspace (feat/workspace-setup)
What changed: Created the workspace with 12 crates (10 in `crates/`, 2 in `tools/`), each holding a placeholder and one passing test. Added a Rust `.gitignore`, this changelog and the glossary.
Why: Gives every later feature a home, with the build and test routine working before there is real code.
Measured: Nothing to measure; no engine stage exists yet.
Concepts: crate, workspace (plus the supporting terms package, library/binary, unit test, lock file)
Unsafe / new dependencies: none

## 2026-12-22: Move CLAUDE.md to the project root (feat/workspace-setup)
What changed: Moved `docs/CLAUDE.md` to `CLAUDE.md`, contents unchanged.
Why: Claude Code loads it automatically at the start of a session only from the root.
Measured: Nothing to measure; no code changed.
Concepts: none
Unsafe / new dependencies: none
