//! `--laptop-test`: runs all benchmarks one after the other, and puts their logs into one
//! file to send back.
//!
//! Each runs in a program of its own, a copy of this one. Windows gives a program only one
//! chance to open its window system, and after a crash the others still get their turn.

use std::{
    collections::BTreeSet,
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use platform::Error;

use crate::{
    benchmark::{CANCELLED, Kind, LOG_SAVED},
    report,
};

pub const OPTION: &str = "--laptop-test";

/// What matters most comes first, in case the battery runs out.
const ORDER: [Kind; 5] = [
    Kind::Quality,
    Kind::Shadows,
    Kind::Branches,
    Kind::Trees,
    Kind::Ground,
];

/// What all of them need: see `Kind::files`.
pub fn files() -> Vec<String> {
    let all: BTreeSet<_> = ORDER.into_iter().flat_map(Kind::files).collect();
    all.into_iter().collect()
}

/// What a benchmark has left behind.
#[derive(Debug, Default, PartialEq)]
struct Left {
    log: Option<PathBuf>,
    is_cancelled: bool,
}

impl Left {
    /// Learns from a line that the benchmark has printed.
    fn read(&mut self, line: &str) {
        if let Some(path) = line.strip_prefix(LOG_SAVED) {
            self.log = Some(path.into());
        }
        self.is_cancelled |= line == CANCELLED;
    }
}

pub fn run() -> Result<(), Error> {
    println!("All {} benchmarks, one after the other.", ORDER.len());
    println!("It takes about half an hour. Each opens a window of its own.");
    println!("The screen must not turn off by itself: see the power settings of Windows.");
    let (date, name) = report::date_and_name("laptop-test");
    let mut path = platform::folder()?.join(format!("{name}.txt"));
    let mut text = format!("understory laptop test\n{date} UTC\n");
    let mut failed = 0;
    for (number, kind) in ORDER.into_iter().enumerate() {
        let option = kind.option();
        println!("\n{} of {}: {option}", number + 1, ORDER.len());
        text += &format!("\n======== {option} ========\n\n");
        let left = match run_one(option) {
            Ok((left, is_well)) => {
                if !is_well {
                    failed += 1;
                    text += "It stopped with an error or a crash.\n\n";
                }
                left
            }
            Err(error) => {
                failed += 1;
                text += &format!("It couldn't be started: {error}\n");
                Left::default()
            }
        };
        let log = left.log.as_deref().map(fs::read_to_string);
        match &log {
            Some(Ok(log)) => text += &log.replace("\r\n", "\n"),
            _ => text += "There is no log.\n",
        }
        // After each, so that something is left if the battery runs out.
        save(&mut path, &text)?;
        if let (Some(Ok(_)), Some(own)) = (log, left.log) {
            // All of it is in the other file now. It does no harm if this one stays.
            let _ = fs::remove_file(own);
        }
        if left.is_cancelled {
            println!("The rest is left out.");
            break;
        }
    }
    println!("\nAll results are in one file: {}", path.display());
    if failed > 0 {
        return Err(format!("{failed} of the benchmarks failed. The file says why").into());
    }
    Ok(())
}

/// Returns what it left, and whether it went well.
fn run_one(option: &str) -> std::io::Result<(Left, bool)> {
    let mut program = Command::new(std::env::current_exe()?)
        .arg(option)
        .stdout(Stdio::piped())
        .spawn()?;
    let mut left = Left::default();
    if let Some(output) = program.stdout.take() {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            println!("{line}");
            left.read(&line);
        }
    }
    Ok((left, program.wait()?.success()))
}

/// Beside the program, or in the folder for temporary files if Windows forbids that.
fn save(path: &mut PathBuf, text: &str) -> std::io::Result<()> {
    let text = text.replace('\n', "\r\n");
    if fs::write(&*path, &text).is_ok() {
        return Ok(());
    }
    let name = path
        .file_name()
        .map(Path::new)
        .unwrap_or(Path::new("log.txt"));
    *path = std::env::temp_dir().join(name);
    fs::write(path, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_benchmark_is_in_it_once() {
        for (option, kind) in Kind::OPTIONS {
            let count = ORDER.iter().filter(|own| **own == kind).count();
            assert_eq!(count, 1, "{option}");
            assert_eq!(kind.option(), option);
            assert!(kind.files().iter().all(|file| files().contains(file)));
        }
    }

    #[test]
    fn it_finds_the_log_and_notices_escape() {
        let mut left = Left::default();
        for line in ["Benchmark running.", "Log saved: C:\\a folder\\log.txt"] {
            left.read(line);
        }
        assert_eq!(left.log, Some("C:\\a folder\\log.txt".into()));
        assert!(!left.is_cancelled);
        left.read(CANCELLED);
        assert!(left.is_cancelled);
    }
}
