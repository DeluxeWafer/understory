//! The benchmark's log: a text file beside the program. It has to be safe to
//! send to anyone, so it never contains names of people or computers, or paths.

use std::{
    cmp::Reverse,
    collections::BTreeMap,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use platform::Power;
use profiler::{Recording, SlowFrame, Tier};

/// How the benchmark ended.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Running,
    Complete,
    Cancelled,
    Failed(String),
}

/// The computer, as far as the timings depend on it.
#[derive(Clone, Debug, Default)]
pub struct Machine {
    pub gpu: String,
    pub driver: String,
    pub backend: String,
    pub window: [u32; 2],
    pub vsync: bool,
}

/// The timings of one viewpoint at one resolution.
#[derive(Clone, Debug)]
pub struct Section {
    pub view: String,
    pub size: [u32; 2],
    /// Before and after measuring.
    pub power: [Power; 2],
    pub recording: Recording,
    /// `None` if this GPU's driver can't say.
    pub memory: Option<Memory>,
}

/// What takes the memory of the GPU.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Memory {
    /// Everything with the same name together, and how many of those there are. The largest
    /// come first.
    pub used: Vec<(String, u64, usize)>,
    /// Including room that nothing uses yet.
    pub reserved: u64,
}

impl Memory {
    /// Of things with these names and bytes.
    pub fn new(things: impl Iterator<Item = (String, u64)>, reserved: u64) -> Self {
        let mut names = BTreeMap::<String, (u64, usize)>::new();
        for (name, bytes) in things {
            let sum = names.entry(name).or_default();
            sum.0 += bytes;
            sum.1 += 1;
        }
        let used = names.into_iter();
        let mut used: Vec<_> = used
            .map(|(name, (sum, count))| (name, sum, count))
            .collect();
        used.sort_by_key(|(_, bytes, _)| Reverse(*bytes));
        Self { used, reserved }
    }

    fn total(&self) -> u64 {
        self.used.iter().map(|(_, bytes, _)| bytes).sum()
    }
}

pub struct Report {
    path: PathBuf,
    title: &'static str,
    /// "2026-12-22 18:05:59"
    date: String,
    processor: String,
    power: Power,
    pub tier: Tier,
    pub machine: Option<Machine>,
    /// The hash of the heights, and the one the reference PC gets.
    pub hash: Option<[u64; 2]>,
    /// The same for the ground maps.
    pub patches_hash: Option<[u64; 2]>,
    pub world_seconds: Option<f32>,
    pub sections: Vec<Section>,
    /// Times that a measurement started again because the window was hidden.
    pub interruptions: u32,
    pub outcome: Outcome,
}

impl Report {
    /// `kind` is "benchmark" or another word that fits a file name. `title` is
    /// the first line.
    pub fn new(kind: &str, title: &'static str) -> Result<Self, platform::Error> {
        let (date, name) = date_and_name(kind);
        Ok(Self {
            path: platform::folder()?.join(format!("{name}.txt")),
            title,
            date,
            processor: platform::processor_name(),
            power: platform::power(),
            tier: Tier::Reference,
            machine: None,
            hash: None,
            patches_hash: None,
            world_seconds: None,
            sections: Vec::new(),
            interruptions: 0,
            outcome: Outcome::Running,
        })
    }

    /// Where the log is saved.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Uses another folder from now on.
    pub fn move_to(&mut self, folder: &Path) {
        if let Some(name) = self.path.file_name() {
            self.path = folder.join(name);
        }
    }

    /// Writes everything known so far, replacing the last version.
    pub fn save(&self) -> std::io::Result<()> {
        // Notepad needs these line ends on older versions of Windows.
        fs::write(&self.path, self.text().replace('\n', "\r\n"))
    }

    fn text(&self) -> String {
        let mut text = String::new();
        // Writing to a String never fails.
        let _ = self.write_text(&mut text);
        text
    }

    fn write_text(&self, text: &mut String) -> std::fmt::Result {
        writeln!(text, "{}\n", self.title)?;
        match &self.outcome {
            Outcome::Running => {
                writeln!(
                    text,
                    "Result:      NOT FINISHED. If the program has closed, it crashed."
                )?;
            }
            Outcome::Complete => writeln!(text, "Result:      complete")?,
            Outcome::Cancelled => writeln!(text, "Result:      CANCELLED before the end")?,
            Outcome::Failed(error) => writeln!(text, "Result:      FAILED: {}", scrub(error))?,
        }
        writeln!(text, "Date:        {} UTC", self.date)?;
        writeln!(text, "Git commit:  {}", env!("GIT_COMMIT"))?;
        writeln!(text, "Processor:   {}", self.processor)?;
        if let Some(machine) = &self.machine {
            writeln!(text, "GPU:         {}", machine.gpu)?;
            writeln!(text, "GPU driver:  {}", scrub(&machine.driver))?;
            writeln!(text, "Backend:     {}", machine.backend)?;
        } else {
            writeln!(text, "GPU:         not opened")?;
        }
        let powers = self.sections.iter().flat_map(|section| section.power);
        let changed = powers.into_iter().any(|power| power != self.power);
        let note = if changed {
            ", but this changed later"
        } else {
            ""
        };
        writeln!(text, "Power:       {}{note}", power_name(self.power))?;
        if let Some(machine) = &self.machine {
            let [width, height] = machine.window;
            writeln!(text, "Window:      {width} x {height}")?;
            let vsync = if machine.vsync {
                "ON: this screen doesn't allow turning it off"
            } else {
                "off"
            };
            writeln!(text, "Vsync:       {vsync}")?;
        }
        let hashes = [
            ("World:       Old Cascades, heights", self.hash),
            ("Ground maps:", self.patches_hash),
        ];
        for (name, hash) in hashes {
            let Some([hash, expected]) = hash else {
                continue;
            };
            let verdict = if hash == expected {
                "same as the reference PC"
            } else {
                "DIFFERENT from the reference PC"
            };
            writeln!(text, "{name} {hash:016x} ({verdict})")?;
        }
        if let Some(seconds) = self.world_seconds {
            writeln!(text, "World made:  in {seconds:.1} s, on 2 processor cores")?;
        }
        if self.interruptions > 0 {
            writeln!(
                text,
                "Interrupted: {}x, because the window was hidden. Those measurements started again.",
                self.interruptions
            )?;
        }
        if self.sections.is_empty() {
            return Ok(());
        }

        let [width, height] = self.tier.picture_size();
        let machine = match self.tier {
            Tier::Reference => "reference PC",
            Tier::Floor => "Steam Deck",
            Tier::Laptop => "test laptop, twice the Steam Deck's",
        };
        writeln!(
            text,
            "\nAll times are in milliseconds per frame. 99th %: 99 of every 100 frames took\n\
             this long or less. Budgets are for the {machine}, at {width} x {height}.\n\
             \"too slow\": how many frames were over budget. OVER: even the average is.\n\
             GPU POST includes stretching the picture to the window.\n\
             Slowest frames: \"at\" is in seconds since measuring began. RENDER PREP is\n\
             record + encode + submit. \"working\": the share of logic and render prep in\n\
             which our thread was running, instead of waiting for something. If the whole\n\
             computer stands still for a moment, that counts as running too."
        )?;
        let mut before = None;
        for section in &self.sections {
            self.write_section(text, section)?;
            if let Some(memory) = &section.memory {
                write_memory(text, memory, before != Some(memory))?;
                before = Some(memory);
            }
        }
        Ok(())
    }

    fn write_section(&self, text: &mut String, section: &Section) -> std::fmt::Result {
        let [width, height] = section.size;
        writeln!(text, "\n{}, {width} x {height}", section.view)?;
        // CLAUDE.md: half the laptop's time at 960 x 600, on battery or not.
        let is_deck_size = self.tier == Tier::Laptop && section.size == self.tier.picture_size();
        let estimates_deck = is_deck_size && !section.power.contains(&Power::Unknown);
        write!(
            text,
            "{:<16}{:>9}{:>9}{:>9}{:>9}{:>9}{:>9}",
            "", "average", "99th %", "maximum", "budget", "frames", "too slow"
        )?;
        writeln!(
            text,
            "{}",
            if estimates_deck {
                "  Deck, estimated"
            } else {
                ""
            }
        )?;
        let has_budget = section.size == self.tier.picture_size();
        for (series, summary) in &section.recording.timings {
            let budget = series.budget_ms(self.tier).filter(|_| has_budget);
            write!(
                text,
                "{:<16}{:>9.3}{:>9.3}{:>9.3}",
                series.name(),
                summary.average,
                summary.percentile_99,
                summary.worst
            )?;
            match budget {
                Some(budget) => write!(text, "{budget:>9.1}")?,
                None => write!(text, "{:>9}", "-")?,
            }
            write!(text, "{:>9}", summary.frames)?;
            match budget {
                Some(_) => write!(text, "{:>9}", summary.over_budget)?,
                None => write!(text, "{:>9}", "-")?,
            }
            if estimates_deck && series.is_gpu() {
                write!(text, "{:>17.3}", summary.average / 2.0)?;
            }
            let over = budget.is_some_and(|budget| summary.average > budget);
            writeln!(text, "{}", if over { "  OVER" } else { "" })?;
        }
        write_slowest(text, &section.recording.slowest)?;
        let mut timings = section.recording.timings.iter();
        if !timings.any(|(series, _)| series.is_gpu()) {
            writeln!(text, "This GPU can't time its work.")?;
        }
        if is_deck_size && !estimates_deck {
            writeln!(
                text,
                "No Steam Deck estimate: can't tell if the laptop was plugged in."
            )?;
        }
        if estimates_deck && section.power.contains(&Power::Battery) {
            writeln!(
                text,
                "On battery, where laptops are often slower: the Steam Deck estimate is a cautious one."
            )?;
        }
        Ok(())
    }
}

/// If `all`, with a line for everything that takes at least 1 MB.
fn write_memory(text: &mut String, memory: &Memory, all: bool) -> std::fmt::Result {
    let mb = |bytes: u64| bytes as f64 / f64::from(1 << 20);
    let (total, reserved) = (mb(memory.total()), mb(memory.reserved));
    writeln!(
        text,
        "GPU memory: {total:.0} MB used, {reserved:.0} MB reserved"
    )?;
    let large = memory
        .used
        .iter()
        .filter(|(_, bytes, _)| all && *bytes >= 1 << 20);
    for (name, bytes, count) in large {
        writeln!(text, "  {name:<30}{:>9.1} MB  in {count}", mb(*bytes))?;
    }
    Ok(())
}

fn write_slowest(text: &mut String, frames: &[SlowFrame]) -> std::fmt::Result {
    let Some(first) = frames.first() else {
        return Ok(());
    };
    write!(text, "{:<16}{:>7}{:>8}", "Slowest frames", "at", "total")?;
    for (name, _) in first.parts() {
        write!(text, "{name:>8}")?;
    }
    writeln!(text, "  working")?;
    for frame in frames {
        write!(text, "{:<16}{:>7.2}{:>8.2}", "", frame.at, frame.total)?;
        for (_, ms) in frame.parts() {
            write!(text, "{ms:>8.2}")?;
        }
        match frame.working {
            Some(share) => writeln!(text, "{:>8.0}%", share * 100.0)?,
            None => writeln!(text, "{:>9}", "-")?,
        }
    }
    Ok(())
}

fn power_name(power: Power) -> &'static str {
    match power {
        Power::PluggedIn => "plugged in",
        Power::Battery => "on battery",
        Power::Unknown => "unknown",
    }
}

/// Takes paths and the names of the user and the computer out of a message.
fn scrub(message: &str) -> String {
    let names = ["USERNAME", "USER", "COMPUTERNAME", "HOSTNAME"].map(std::env::var);
    let names: Vec<_> = names.into_iter().flatten().collect();
    scrub_names(message, &names)
}

fn scrub_names(message: &str, names: &[String]) -> String {
    let mut result = String::new();
    for line in message.lines() {
        let mut words = Vec::new();
        for word in line.split_whitespace() {
            let bare = word.trim_start_matches(|letter: char| "\"'`(<[".contains(letter));
            let is_path = word.contains('\\') || word.contains(":/") || bare.starts_with('/');
            if is_path {
                words.push("(path)".to_owned());
                // Paths can contain spaces, so nothing after one is safe.
                break;
            }
            let is_name = |name: &String| {
                !name.is_empty() && word.to_lowercase().contains(&name.to_lowercase())
            };
            let word = if names.iter().any(is_name) {
                "(name)"
            } else {
                word
            };
            words.push(word.to_owned());
        }
        if !result.is_empty() {
            result.push_str("\n  ");
        }
        result.push_str(&words.join(" "));
    }
    result
}

/// Now, for people and as part of a file name that begins with `kind`.
pub fn date_and_name(kind: &str) -> (String, String) {
    let date = utc(SystemTime::now());
    let letters = date.chars().filter(|letter| *letter != ':');
    let name: String = letters
        .map(|letter| if letter == ' ' { '-' } else { letter })
        .collect();
    let name = format!("{kind}-{name}");
    (date, name)
}

/// Date and time in the UTC time zone, because Rust's standard library doesn't
/// know the local one.
fn utc(time: SystemTime) -> String {
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let (mut days, second) = (seconds / 86_400, seconds % 86_400);
    let is_leap =
        |year: u64| year.is_multiple_of(4) && !year.is_multiple_of(100) || year.is_multiple_of(400);
    let mut year = 1970;
    while days >= 365 + u64::from(is_leap(year)) {
        days -= 365 + u64::from(is_leap(year));
        year += 1;
    }
    let february = 28 + u64::from(is_leap(year));
    let mut month = 1;
    for length in [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
        if days < length {
            break;
        }
        days -= length;
        month += 1;
    }
    format!(
        "{year}-{month:02}-{:02} {:02}:{:02}:{:02}",
        days + 1,
        second / 3600,
        second / 60 % 60,
        second % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use profiler::{Series, Stage, Summary};
    use std::time::Duration;

    fn report(tier: Tier, size: [u32; 2], power: Power) -> Report {
        let summary = |average| Summary {
            average,
            percentile_99: 5.0,
            worst: 6.5,
            frames: 1234,
            over_budget: 7,
        };
        let mut report = Report::new("benchmark", "understory benchmark").unwrap();
        report.tier = tier;
        report.power = power;
        report.machine = Some(Machine {
            gpu: "AMD Radeon(TM) 610M".to_owned(),
            driver: "AMD 26.12.1".to_owned(),
            backend: "vulkan".to_owned(),
            window: [1280, 720],
            vsync: false,
        });
        report.hash = Some([0xAB, 0xAB]);
        report.sections.push(Section {
            view: "Top down".to_owned(),
            size,
            power: [power; 2],
            memory: None,
            recording: Recording {
                timings: vec![
                    (Series::Stage(Stage::Terrain), summary(3.0)),
                    (Series::Stage(Stage::Ui), summary(1.5)),
                    (Series::Stage(Stage::RenderPrep), summary(0.5)),
                ],
                slowest: vec![SlowFrame {
                    at: 9.75,
                    total: 3.5,
                    working: Some(0.25),
                    ..SlowFrame::default()
                }],
            },
        });
        report
    }

    #[test]
    fn known_moments_have_the_right_date() {
        let date = |seconds| utc(UNIX_EPOCH + Duration::from_secs(seconds));
        assert_eq!(date(0), "1970-01-01 00:00:00");
        assert_eq!(date(951_782_400), "2000-02-29 00:00:00");
        assert_eq!(date(1_798_761_599), "2026-12-31 23:59:59");
        assert_eq!(date(1_798_761_600), "2027-01-01 00:00:00");
    }

    #[test]
    fn laptop_at_960_x_600_gets_budgets_and_a_deck_estimate() {
        let text = report(Tier::Laptop, [960, 600], Power::PluggedIn).text();
        let line = |name| text.lines().find(|line| line.starts_with(name)).unwrap();
        let words = |name| line(name).split_whitespace().collect::<Vec<_>>();
        assert!(text.contains("Deck, estimated"));
        let terrain = [
            "GPU", "TERRAIN", "3.000", "5.000", "6.500", "4.0", "1234", "7", "1.500",
        ];
        assert_eq!(words("GPU TERRAIN"), terrain);
        assert!(line("GPU UI").ends_with("OVER"));
        // The Deck estimate and the floor budgets are for the GPU only.
        let prep = [
            "CPU", "RENDER", "PREP", "0.500", "5.000", "6.500", "-", "1234", "-",
        ];
        assert_eq!(words("CPU RENDER PREP"), prep);
        assert!(text.contains("same as the reference PC"));
    }

    #[test]
    fn slowest_frames_say_when_and_why() {
        let text = report(Tier::Reference, [1920, 1080], Power::PluggedIn).text();
        let mut lines = text
            .lines()
            .skip_while(|line| !(line.starts_with("Slowest frames ") && line.contains("submit")));
        let mut words = || lines.next().unwrap().split_whitespace().collect::<Vec<_>>();
        let names = [
            "Slowest", "frames", "at", "total", "wait", "logic", "record", "encode", "submit",
            "present", "other", "working",
        ];
        assert_eq!(words(), names);
        let frame = [
            "9.75", "3.50", "0.00", "0.00", "0.00", "0.00", "0.00", "0.00", "3.50", "25%",
        ];
        assert_eq!(words(), frame);
    }

    #[test]
    fn memory_is_added_up_by_name_and_listed_when_it_changes() {
        let things = |sizes: &[(&str, u64)]| {
            let things = sizes.iter().map(|(name, mb)| (name.to_string(), mb << 20));
            Some(Memory::new(
                things.collect::<Vec<_>>().into_iter(),
                64 << 20,
            ))
        };
        let mut report = report(Tier::Reference, [1920, 1080], Power::PluggedIn);
        let memories = [
            things(&[("trees", 3), ("lists", 8), ("trees", 9), ("tiny", 0)]),
            things(&[("lists", 8), ("trees", 12)]),
            None,
        ];
        let section = report.sections[0].clone();
        report.sections = [0, 0, 1, 2]
            .map(|number: usize| Section {
                memory: memories[number].clone(),
                ..section.clone()
            })
            .to_vec();
        let text = report.text();
        let lines: Vec<_> = (text.lines())
            .filter(|line| line.contains(" MB"))
            .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect();
        let total = "GPU memory: 20 MB used, 64 MB reserved";
        assert_eq!(
            lines,
            [
                total,
                "trees 12.0 MB in 2",
                "lists 8.0 MB in 1",
                total,
                total,
                "trees 12.0 MB in 1",
                "lists 8.0 MB in 1",
            ]
        );
    }

    #[test]
    fn deck_is_only_estimated_on_a_laptop_at_960_x_600() {
        let laptop = |power| report(Tier::Laptop, [960, 600], power).text();
        assert!(laptop(Power::PluggedIn).contains("Deck, estimated"));
        assert!(!laptop(Power::PluggedIn).contains("On battery"));
        // The log says so when it was on battery.
        assert!(laptop(Power::Battery).contains("Deck, estimated"));
        assert!(laptop(Power::Battery).contains("On battery"));
        assert!(!laptop(Power::Unknown).contains("Deck, estimated"));
        assert!(laptop(Power::Unknown).contains("No Steam Deck estimate"));
        for (tier, size) in [
            (Tier::Laptop, [1920, 1080]),
            (Tier::Reference, [960, 600]),
            (Tier::Reference, [1920, 1080]),
        ] {
            let text = report(tier, size, Power::PluggedIn).text();
            assert!(!text.contains("stimate"), "{text}");
        }
    }

    #[test]
    fn errors_are_logged_without_names_or_paths() {
        let names = ["Sam".to_owned(), "SAMS-LAPTOP".to_owned()];
        let scrub = |message| scrub_names(message, &names);
        assert_eq!(
            scrub("lost device (code 5)\nfile \"C:\\Users\\Sam Smith\\a.rs\" is missing"),
            "lost device (code 5)\n  file (path)"
        );
        assert_eq!(
            scrub("opened by sam on sams-laptop"),
            "opened by (name) on (name)"
        );
        assert_eq!(scrub("see /home/sam/x or C:/x"), "see (path)");
        assert_eq!(scrub("Vulkan/DX12 failed"), "Vulkan/DX12 failed");
        let mut report = report(Tier::Reference, [1920, 1080], Power::PluggedIn);
        report.outcome = Outcome::Failed("broke at C:\\x".to_owned());
        assert!(report.text().contains("FAILED: broke at (path)"));
    }
}
