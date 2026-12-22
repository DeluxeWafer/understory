//! Tracy zones, budget table, alarms and on-screen graph.

/// This crate's name, filled in by Cargo at compile time. A placeholder until
/// the crate has real contents.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_is_wired_into_the_workspace() {
        assert_eq!(CRATE_NAME, "profiler");
    }
}
