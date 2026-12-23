//! Runs before the game is compiled, and puts the git commit into it, so that a
//! benchmark log says which version it measured.

use std::process::Command;

fn git(arguments: &[&str]) -> Option<String> {
    let output = Command::new("git").args(arguments).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    output.status.success().then(|| text.trim().to_owned())
}

fn main() {
    // Run again when the code or the commit changes.
    for path in ["../../crates", "../../Cargo.toml", "../../Cargo.lock"] {
        println!("cargo::rerun-if-changed={path}");
    }
    if let Some(folder) = git(&["rev-parse", "--absolute-git-dir"]) {
        println!("cargo::rerun-if-changed={folder}/logs/HEAD");
    }
    let mut commit = git(&["rev-parse", "--short=12", "HEAD"]).unwrap_or("unknown".to_owned());
    if git(&["status", "--porcelain"]).is_some_and(|changes| !changes.is_empty()) {
        commit += " with uncommitted changes";
    }
    println!("cargo::rustc-env=GIT_COMMIT={commit}");
}
