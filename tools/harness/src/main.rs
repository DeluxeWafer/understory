//! Benchmarks, determinism checks and settings parity test.

/// This crate's name, filled in by Cargo at compile time. A placeholder until
/// the crate has real contents.
const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

fn main() {
    println!("{CRATE_NAME}: nothing here yet");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_is_wired_into_the_workspace() {
        assert_eq!(CRATE_NAME, "harness");
    }
}
