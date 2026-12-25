//! Reads what "Save for the game" in `tools/twig_lab` writes: twigs as flat cards of
//! two sizes, and the pictures on them. `forGame` there writes it.
//!
//! A twig starts at 0 and grows along x. Its upper side is y.

use crate::trees::Vector;

/// Two crossed cards have two of these each: their plain piece and their tip.
pub struct Twigs {
    /// Along each side of a picture of a small card, in pixels.
    pub side: usize,
    /// The same for a large one.
    pub large_side: usize,
    /// Between these distances small cards change to large ones, in metres.
    pub change: [f32; 2],
    /// How much stronger or weaker the change from dark to light can be on a card.
    pub uneven: f32,
    /// How far a card reaches to both sides, for every plane and then for a plain
    /// piece and a tip.
    pub reach: Vec<[f32; 2]>,
    /// Plain, tip, and the same with fewer needles. The first row is where a card
    /// begins. The last part says how much of a pixel is covered.
    pub small: Vec<Vec<[u8; 4]>>,
    pub all: Vec<Twig>,
}

pub struct Twig {
    /// Years.
    pub age: u32,
    pub cards: Vec<Card>,
    pub wood: Vec<Wood>,
    pub large: Vec<LargeCard>,
    /// One for each large card. Colours are less where less is covered.
    pub pictures: Vec<Vec<[u8; 4]>>,
}

/// A small card.
pub struct Card {
    /// The middle of its lower and its upper edge.
    pub from: Vector,
    pub to: Vector,
    pub side: Vector,
    pub up: Vector,
    /// Which plane, and which of the four pictures.
    pub plane: usize,
    pub picture: usize,
    /// How large it is, as a part of the full size.
    pub size: f32,
    /// Which part of the picture's length it shows, and whether it is mirrored.
    pub shows: [f32; 2],
    pub mirrored: bool,
}

/// Wood of one year, from one end to the other.
pub struct Wood {
    pub ends: [(Vector, f32); 2],
    /// Whether it is so thick that a picture on a small card isn't enough.
    pub thick: bool,
}

pub struct LargeCard {
    pub corner: Vector,
    /// From there to the ends of its other edges.
    pub along: Vector,
    pub across: Vector,
    pub up: Vector,
}

struct Rest<'a>(&'a [u8]);

impl Rest<'_> {
    fn take(&mut self, count: usize) -> Result<&[u8], &'static str> {
        let (taken, rest) = (self.0.split_at_checked(count)).ok_or("the twigs are cut off")?;
        self.0 = rest;
        Ok(taken)
    }

    fn numbers<const N: usize>(&mut self) -> Result<[usize; N], &'static str> {
        let words = self.take(N * 4)?.as_chunks().0;
        Ok(std::array::from_fn(|i| {
            u32::from_le_bytes(words[i]) as usize
        }))
    }

    fn floats<const N: usize>(&mut self) -> Result<[f32; N], &'static str> {
        let words = self.take(N * 4)?.as_chunks().0;
        let floats = std::array::from_fn(|i| f32::from_le_bytes(words[i]));
        if floats.iter().all(|float| float.is_finite()) {
            Ok(floats)
        } else {
            Err("a number in the twigs is broken")
        }
    }

    fn picture(&mut self, side: usize) -> Result<Vec<[u8; 4]>, &'static str> {
        Ok(self.take(side * side * 4)?.as_chunks().0.to_vec())
    }
}

impl Twigs {
    pub fn read(bytes: &[u8]) -> Result<Self, &'static str> {
        let mut rest = Rest(bytes);
        if rest.take(8)? != b"TWIGS 01" {
            return Err("not twigs from this version of the twig lab");
        }
        let [recipe, side, large_side, planes, count] = rest.numbers()?;
        if side.max(large_side).max(planes) > 1 << 12 {
            return Err("the pictures of the twigs are too large");
        }
        let [from, to, uneven] = rest.floats()?;
        let reach: Result<_, _> = (0..planes * 2).map(|_| rest.floats()).collect();
        let small: Result<_, _> = (0..4).map(|_| rest.picture(side)).collect();
        let all: Result<_, _> = (0..count).map(|_| twig(&mut rest, large_side)).collect();
        let twigs = Self {
            side,
            large_side,
            change: [from, to],
            uneven,
            reach: reach?,
            small: small?,
            all: all?,
        };
        let cards = twigs.all.iter().flat_map(|twig| &twig.cards);
        if cards.into_iter().any(|card| card.plane >= planes) {
            return Err("a card of the twigs has no width");
        }
        // The recipe itself is last, for people.
        if rest.0.len() == recipe {
            Ok(twigs)
        } else {
            Err("the twigs have a wrong length")
        }
    }
}

fn twig(rest: &mut Rest, large_side: usize) -> Result<Twig, &'static str> {
    let [age, cards, wood, groups] = rest.numbers()?;
    let card = |_| {
        let [a, b, c, kind, d, e, f, size, g, h, i, shows, j, k, l, first] = rest.floats()?;
        Ok(Card {
            from: [a, b, c],
            to: [d, e, f],
            side: [g, h, i],
            up: [j, k, l],
            plane: kind as usize / 4,
            picture: kind as usize % 4,
            size,
            shows: [first, first + shows.abs()],
            mirrored: shows < 0.0,
        })
    };
    let cards: Result<_, _> = (0..cards).map(card).collect();
    let wood: Result<_, _> = (0..wood)
        .map(|_| {
            let [a, b, c, first, d, e, f, last, _, _, _, kind] = rest.floats()?;
            Ok(Wood {
                ends: [([a, b, c], first), ([d, e, f], last)],
                thick: kind > 0.5,
            })
        })
        .collect();
    let large: Result<_, _> = (0..groups * 2)
        .map(|_| {
            let [a, b, c, _, d, e, f, _, g, h, i, _, j, k, l, _] = rest.floats()?;
            Ok(LargeCard {
                corner: [a, b, c],
                along: [d, e, f],
                across: [g, h, i],
                up: [j, k, l],
            })
        })
        .collect();
    let pictures: Result<_, _> = (0..groups * 2).map(|_| rest.picture(large_side)).collect();
    Ok(Twig {
        age: age as u32,
        cards: cards?,
        wood: wood?,
        large: large?,
        pictures: pictures?,
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// One twig for every age from 1 to 4, each of one piece with crossed cards and one
    /// group. Written like `forGame` in the twig lab does.
    pub fn file() -> Vec<u8> {
        let mut bytes = b"TWIGS 01".to_vec();
        let whole = |bytes: &mut Vec<u8>, numbers: &[u32]| {
            bytes.extend(numbers.iter().flat_map(|number| number.to_le_bytes()));
        };
        let floats = |bytes: &mut Vec<u8>, numbers: &[f32]| {
            bytes.extend(numbers.iter().flat_map(|number| number.to_le_bytes()));
        };
        whole(&mut bytes, &[2, 512, 128, 2, 4]);
        floats(&mut bytes, &[0.4, 1.1, 0.5]);
        floats(
            &mut bytes,
            &[0.024, 0.02, 0.024, 0.02, 0.022, 0.02, 0.022, 0.02],
        );
        for picture in 0..4 {
            bytes.extend([picture, 100, 50, 255].repeat(512 * 512));
        }
        for age in 1..=4u8 {
            let long = 0.1 * f32::from(age);
            whole(&mut bytes, &[u32::from(age), 2, 1, 1]);
            for (plane, side) in [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0]].into_iter().enumerate() {
                let kind = plane as f32 * 4.0 + 1.0;
                floats(&mut bytes, &[0.0, 0.0, 0.0, kind, long, 0.0, 0.0, 1.0]);
                floats(&mut bytes, &side);
                floats(&mut bytes, &[-1.25, 0.0, 1.0, 0.0, -0.25]);
            }
            floats(&mut bytes, &[0.0, 0.0, 0.0, 0.002, long, 0.0, 0.0, 0.001]);
            floats(&mut bytes, &[0.5, 0.4, 0.3, 1.0]);
            for across in [[0.0, 0.0, 0.05], [0.0, 0.05, 0.0]] {
                floats(&mut bytes, &[0.0, 0.0, 0.0, 0.0, long, 0.0, 0.0, 0.0]);
                floats(&mut bytes, &across);
                floats(&mut bytes, &[0.0, 0.0, 1.0, 0.0, 0.0]);
            }
            bytes.extend([age, 50, 25, 128].repeat(128 * 128 * 2));
        }
        bytes.extend(b"{}");
        bytes
    }

    #[test]
    fn everything_in_the_file_is_read() {
        let twigs = Twigs::read(&file()).unwrap();
        assert_eq!([twigs.side, twigs.large_side], [512, 128]);
        assert_eq!((twigs.change, twigs.uneven), ([0.4, 1.1], 0.5));
        assert_eq!(twigs.small[3][7], [3, 100, 50, 255]);
        let last = &twigs.all[3];
        assert_eq!(last.age, 4);
        let card = &last.cards[1];
        assert_eq!((card.plane, card.picture, card.size), (1, 1, 1.0));
        assert_eq!((card.shows, card.mirrored), ([-0.25, 1.0], true));
        assert_eq!((card.side, card.up), ([0.0, 1.0, 0.0], [0.0, 1.0, 0.0]));
        assert!(last.wood[0].thick);
        assert_eq!(last.wood[0].ends[1], ([0.4, 0.0, 0.0], 0.001));
        assert_eq!(last.large[1].across, [0.0, 0.05, 0.0]);
        assert_eq!(last.pictures[1][0], [4, 50, 25, 128]);
    }

    #[test]
    fn damaged_files_are_refused() {
        let bytes = file();
        for length in [0, 7, 20, 100, bytes.len() - 1] {
            assert!(Twigs::read(&bytes[..length]).is_err(), "{length}");
        }
        assert!(Twigs::read(&[&bytes[..], &[0]].concat()).is_err());
        // The first number of `change` is infinite.
        let mut wrong = bytes.clone();
        wrong[28..32].copy_from_slice(&f32::INFINITY.to_le_bytes());
        assert!(Twigs::read(&wrong).is_err());
    }
}
