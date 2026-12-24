//! The colours of leaves, for every species. Chosen in a debug panel, and kept
//! in assets/leaf_colors.txt.

use render::LeafColors;

use crate::trees::SPECIES;

/// How it was when the game was built.
const SAVED: &str = include_str!("../../../assets/leaf_colors.txt");
const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/leaf_colors.txt");
const START: &str = "\
# The colours of leaves: red, green and blue from 0 to 255. Written by \"Save\" in
# the \"Leaf colours\" panel. Species that aren't here look like their pictures.
# Species: near the branch, at the tips, treetop, percent of the treetop's colour
";

/// Red, green and blue, as in a colour picker.
pub type Color = [u8; 3];

/// Colours for the leaves of one species.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Leaves {
    pub near_branch: Color,
    pub tips: Color,
    pub top: Color,
    /// How much of `top` there is at the very top, in percent. Less further down,
    /// and none at the ground.
    pub top_percent: u8,
}

impl Leaves {
    /// One colour everywhere.
    pub fn plain(color: Color) -> Self {
        Self {
            near_branch: color,
            tips: color,
            top: color,
            top_percent: 0,
        }
    }

    /// What to multiply the pictures of leaves with, given their average colour.
    fn for_renderer(&self, average: Color) -> LeafColors {
        let times = |color: Color| {
            // Colours here are close to square roots of the light.
            std::array::from_fn(|part| {
                (f32::from(color[part]) / f32::from(average[part]).max(1.0)).powi(2)
            })
        };
        LeafColors {
            near_branch: times(self.near_branch),
            tips: times(self.tips),
            top: times(self.top),
            top_share: f32::from(self.top_percent) / 100.0,
        }
    }
}

/// The colours of every species, in the order of [`SPECIES`]. `None` for leaves
/// that look like their pictures.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Palette(pub [Option<Leaves>; SPECIES.len()]);

impl Palette {
    pub fn saved() -> Self {
        Self::read(SAVED).unwrap_or_else(|line| {
            log::error!("can't read this line of leaf_colors.txt: {line}");
            Self::default()
        })
    }

    pub fn save(&self) -> std::io::Result<()> {
        std::fs::write(FILE, self.write())
    }

    pub fn for_renderer(&self, species: usize, average: Option<Color>) -> LeafColors {
        let chosen = self.0[species].zip(average);
        chosen.map_or(LeafColors::default(), |(leaves, average)| {
            leaves.for_renderer(average)
        })
    }

    fn write(&self) -> String {
        let mut text = START.to_owned();
        for ((name, _), leaves) in SPECIES.iter().zip(&self.0) {
            let Some(leaves) = leaves else { continue };
            let [a, b, c] = [leaves.near_branch, leaves.tips, leaves.top]
                .map(|[red, green, blue]| format!("{red} {green} {blue}"));
            text += &format!("{name}: {a}, {b}, {c}, {}\n", leaves.top_percent);
        }
        text
    }

    /// Or else the line that is wrong.
    fn read(text: &str) -> Result<Self, &str> {
        let mut palette = Self::default();
        for line in text.lines() {
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let (species, leaves) = read_line(line).ok_or(line)?;
            palette.0[species] = Some(leaves);
        }
        Ok(palette)
    }
}

fn read_line(line: &str) -> Option<(usize, Leaves)> {
    let (name, colors) = line.split_once(':')?;
    let species = SPECIES.iter().position(|(own, _)| *own == name.trim())?;
    let mut parts = colors.split(',');
    let mut color = || {
        let mut numbers = parts.next()?.split_whitespace().map(str::parse);
        let mut number = || numbers.next()?.ok();
        Some([number()?, number()?, number()?])
    };
    let [near_branch, tips, top] = [color()?, color()?, color()?];
    let top_percent: u8 = parts.next()?.trim().parse().ok()?;
    let leaves = Leaves {
        near_branch,
        tips,
        top,
        top_percent: top_percent.min(100),
    };
    Some((species, leaves))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_palette_survives_being_a_file() {
        let mut palette = Palette::default();
        assert_eq!(Palette::read(START), Ok(palette.clone()));
        palette.0[1] = Some(Leaves {
            near_branch: [1, 2, 3],
            tips: [40, 50, 60],
            top: [255, 0, 7],
            top_percent: 35,
        });
        palette.0[7] = Some(Leaves::plain([9, 90, 200]));
        assert_eq!(Palette::read(&palette.write()), Ok(palette));
        let wrong = "Western hemlock: 1 2, 3 4 5, 6 7 8, 0";
        assert_eq!(Palette::read(wrong), Err(wrong));
        assert!(Palette::read("Oak: 1 2 3, 3 4 5, 6 7 8, 0").is_err());
    }

    #[test]
    fn the_file_in_the_game_can_be_read() {
        assert!(Palette::read(SAVED).is_ok());
    }

    #[test]
    fn the_average_colour_changes_nothing() {
        let mut palette = Palette::default();
        palette.0[0] = Some(Leaves::plain([80, 110, 60]));
        let own = palette.for_renderer(0, Some([80, 110, 60]));
        assert_eq!(own, LeafColors::default());
        assert_eq!(palette.for_renderer(1, Some([1, 2, 3])), own);
        // Twice as large a number is four times the light.
        let dark = palette.for_renderer(0, Some([40, 55, 30]));
        assert_eq!(dark.tips, [4.0; 3]);
    }
}
