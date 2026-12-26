//! How fast trees get taller and their limbs thicker, from measurements of Douglas-firs.
//! Where the numbers come from, and what they leave out, is in docs/GROWTH.md.

/// Of a trunk where it gets measured, in metres.
const BREAST: f32 = 1.3716;

/// DeMars and Herman (1987), equation 1 in metres: dominant Douglas-firs between McKenzie
/// Pass and Stevens Pass.
const HEIGHT: [f32; 5] = [0.6192, -1.6274, 240.29, 1026.83, -1.4];

/// Weiskittel, Maguire and Monserud (2007), table 5: branches in plantations of 8 to 22
/// years. For 1, the diameter in mm, its logarithm, whether it is from a ring, how high
/// in the crown it is, how sparse the crown is, and the middle of the crown in metres. The
/// growth of the trunk is left out: its unit is unclear, and it hardly matters.
const THICKER: [f32; 7] = [-0.8201, -0.0646, 0.9564, 0.3232, 1.1801, -0.3202, 0.0365];
/// The average in that study.
const SPARSE: f32 = 5.0;
/// The middle of the crown of its tallest trees. Beyond that, the rule isn't measured.
const HIGHEST_MIDDLE: f32 = 17.0;

/// Kershaw, Maguire and Hann (1990): on average, a branch doesn't get thicker in its last
/// 8 years. It lives for 24.
pub const LAST_YEARS: f32 = 8.0;

/// `grows` as in `Habit`.
#[derive(Clone, Copy, Debug)]
pub struct Height {
    pub at_100: f32,
    pub to_breast: f32,
}

impl Height {
    /// The part of the rule that stays, and the one that belongs to the age.
    fn parts(&self) -> [f32; 2] {
        let [a, b, c, d, _] = HEIGHT;
        let tall = self.at_100 - BREAST;
        [a + b / tall, c + d / tall]
    }

    /// Years since it was a seedling.
    pub fn years(&self, height: f32) -> f32 {
        if height <= BREAST {
            return self.to_breast * (height / BREAST).max(0.0);
        }
        let [stays, ages] = self.parts();
        // Very tall trees would never get there.
        let left = ((self.at_100 - BREAST) / (height - BREAST) - stays).max(0.02);
        self.to_breast + (left / ages).powf(1.0 / HEIGHT[4])
    }

    pub fn height(&self, years: f32) -> f32 {
        if years <= self.to_breast {
            return BREAST * (years / self.to_breast).max(0.0);
        }
        let [stays, ages] = self.parts();
        let age = years - self.to_breast;
        BREAST + (self.at_100 - BREAST) / (stays + ages * age.powf(HEIGHT[4]))
    }
}

/// How many mm a limb gets thicker in a year. `up` is 1.1 at the top of the crown and 0.1
/// at its lowest branch, and `ring` is 1 for the strong ones of a yearly ring, and 0 for
/// those between.
pub fn thicker(across: f32, ring: f32, up: f32, middle: f32) -> f32 {
    let [one, thick, log, of_ring, high, sparse, tall] = THICKER;
    let sum = one + thick * across + log * across.ln() + of_ring * ring + high * up;
    (sum + sparse * SPARSE + tall * middle.min(HIGHEST_MIDDLE)).exp()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heights_are_those_of_the_printed_table() {
        // Table 2 of DeMars and Herman.
        for (at_100, age, height) in [
            (44.0, 10.0, 5.2),
            (44.0, 50.0, 26.6),
            (44.0, 100.0, 44.0),
            (44.0, 250.0, 62.5),
            (20.0, 100.0, 20.0),
            (50.0, 270.0, 72.0),
        ] {
            let rule = Height {
                at_100,
                to_breast: 8.0,
            };
            assert!((rule.height(age + 8.0) - height).abs() < 0.15, "{height}");
            assert!((rule.years(rule.height(age + 8.0)) - age - 8.0).abs() < 0.5);
        }
    }

    #[test]
    fn limbs_grow_as_fast_as_the_measured_ones() {
        // The averages of all branches in the study: 24.2 mm thick, 0.57 up the crown and
        // 9.6 m to its middle. They grew by 1.6 mm in a year, some faster and some slower.
        let average = thicker(24.17, 0.6, 0.57, 9.6);
        assert!((1.0..2.0).contains(&average), "{average}");
        // Fastest at about 15 mm.
        let at = |across| thicker(across, 1.0, 1.0, 10.0);
        assert!(at(14.8) > at(8.0) && at(14.8) > at(25.0));
    }
}
