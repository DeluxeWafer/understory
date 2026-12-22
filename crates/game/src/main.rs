//! Everything specific to this game.

use platform::{App, Error, Frame, FramePhase, WindowSettings};
use profiler::{Profiler, Tier};
use render::LinearColor;

/// This crate's name, filled in by Cargo at compile time.
const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

/// Dark forest green, #103819 in a colour picker.
const BACKGROUND: LinearColor = LinearColor {
    r: 0.005,
    g: 0.04,
    b: 0.01,
};

struct Game {
    profiler: Profiler,
}

impl App for Game {
    fn draw(&mut self, frame: &mut Frame) {
        self.profiler.begin_drawing(frame);
        render::clear_screen(frame, BACKGROUND, &mut self.profiler);
        self.profiler.draw_graph(frame);
    }

    fn phase(&mut self, phase: FramePhase) {
        self.profiler.phase(phase);
    }
}

fn main() -> Result<(), Error> {
    // Our own messages at `info`, everyone else's at `warn`. Set the RUST_LOG
    // environment variable to see more.
    let filter = env_logger::Env::default().default_filter_or("warn,platform=info,game=info");
    env_logger::Builder::from_env(filter).init();

    platform::run(
        WindowSettings {
            title: "understory",
            width: 1280,
            height: 720,
        },
        Game {
            profiler: Profiler::new(Tier::Reference),
        },
    )?;
    log::info!("{CRATE_NAME} exited cleanly");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_is_wired_into_the_workspace() {
        assert_eq!(CRATE_NAME, "game");
    }

    #[test]
    fn background_is_a_dark_green() {
        let LinearColor { r, g, b } = BACKGROUND;
        assert!(g > r && g > b, "green is the strongest channel");
        assert!(g < 0.1, "dark");
    }
}
