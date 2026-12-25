//! The file with a tree whose branches are shared: every kind of branch is in it once,
//! together with all the places on the tree where it grows. `treeForGame` in
//! `tools/twig_lab/index.html` writes it.

use crate::impostor::{ALL_SIDES, HEIGHT, Pictures, ROWS, SIDES, WIDTH};

pub(crate) type Image = Vec<[u8; 4]>;

/// From how many directions it was measured what a simple branch lacks. Must match
/// branches.wgsl and choose_branches.wgsl.
pub(crate) const DIRECTIONS: usize = 49;
/// A whole branch is at most this many cards.
pub(crate) const CARDS: usize = 3;
/// Two for every plane of small cards. Must match branches.wgsl.
pub(crate) const MOST_REACHES: usize = 6;

/// One tree. A branch grows along x from the origin, with y up.
#[derive(Clone, Debug)]
pub struct BranchedTree {
    /// Metres.
    pub height: f32,
    /// Of the widest part, from the trunk.
    pub radius: f32,
    /// From the foot up: x, y, z and the radius, for both ends of every piece.
    pub trunk: Vec<[[f32; 4]; 2]>,
    pub change: BranchChange,
    pub(crate) kinds: Vec<Kind>,
    pub(crate) places: Vec<Place>,
    pub(crate) looks: Looks,
    /// Towards the camera, for every number in `Kind::lacks`.
    pub(crate) directions: Vec<[f32; 3]>,
    /// The twigs on small cards, as [`crate::Materials`] want them.
    pub small: Vec<Image>,
    pub small_side: usize,
    /// Of groups of twigs. Colours times how solid they are, like all that follow.
    pub(crate) groups: Vec<Image>,
    pub(crate) group_side: usize,
    /// Of whole branches: two for every kind.
    pub(crate) branches: Vec<Image>,
    pub(crate) branch_side: usize,
    /// Which way what is on those faces, half as large.
    pub(crate) facing: Vec<Image>,
    far: [Vec<Image>; 2],
}

/// When branches change from one level of detail to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BranchChange {
    /// Between these distances from the camera, in metres, small cards change to groups.
    pub small: [f32; 2],
    /// Closer than the first number a branch is always groups, and further away than the
    /// second never.
    pub groups: [f32; 2],
    /// In between, a branch becomes groups where so many pixels would appear, in a
    /// picture 1080 pixels tall. Less is clearer, and takes longer.
    pub pixels: f32,
    /// Over which part of the distance it fades.
    pub fade: f32,
    /// Trees are one picture from this many metres on.
    pub picture: f32,
}

/// How to draw the cards.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Looks {
    /// How much more small cards go from dark to light, at most.
    pub uneven: f32,
    /// How solid and how bright groups are, and whole branches.
    pub groups: [f32; 2],
    pub branches: [f32; 2],
    /// The same for pictures of the whole tree.
    pub far: [f32; 2],
    /// As a colour picker shows it, from 0 to 1.
    pub wood: [f32; 3],
    /// How far small cards reach to the left and right, for both pictures of each plane.
    pub reach: Vec<[f32; 2]>,
}

/// Numbers as the shaders read them: see branches.wgsl.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Kind {
    /// Where the branch ends, and how long it is.
    pub tip: [f32; 4],
    /// Square metres that whole branches don't show, from every direction.
    pub lacks: Vec<f32>,
    pub small: Vec<[f32; 16]>,
    pub groups: Vec<[f32; 16]>,
    pub wood: Vec<[f32; 8]>,
    pub cards: Vec<[f32; 12]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Place {
    pub kind: usize,
    /// Where it begins, and its size.
    pub at: [f32; 4],
    /// Along it, and how much light there is where it begins.
    pub along: [f32; 4],
    /// To its side, and how much light there is at its tip.
    pub side: [f32; 4],
}

struct Rest<'a>(&'a [u8]);

impl Rest<'_> {
    fn take(&mut self, count: usize) -> Result<&[u8], &'static str> {
        let (taken, rest) = (self.0.split_at_checked(count)).ok_or("the tree is cut off")?;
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
            Err("a number in the tree is broken")
        }
    }

    fn rows<const N: usize>(&mut self, count: usize) -> Result<Vec<[f32; N]>, &'static str> {
        (0..count).map(|_| self.floats()).collect()
    }

    fn images(&mut self, count: usize, pixels: usize) -> Result<Vec<Image>, &'static str> {
        let image = |_| Ok(self.take(pixels * 4)?.as_chunks().0.to_vec());
        (0..count).map(image).collect()
    }
}

impl BranchedTree {
    pub fn read(bytes: &[u8]) -> Result<Self, &'static str> {
        let mut rest = Rest(bytes);
        if rest.take(8)? != b"BRANCH02" {
            return Err("not a tree from this version of the twig lab");
        }
        let [recipe, small_side, group_side, groups, branch_side] = rest.numbers()?;
        let [branches, planes, kinds, places, trunk] = rest.numbers()?;
        let sides = [small_side, group_side, branch_side];
        // Smaller versions of images are made by halving them, in blocks of 4 pixels.
        if sides
            .iter()
            .any(|side| side % 8 != 0 || !(8..=4096).contains(side))
        {
            return Err("the pictures of the tree have a size that doesn't work");
        }
        let [height, radius, near, far, uneven, least, most, pixels] = rest.floats()?;
        let [fade, picture, group_cover, group_light] = rest.floats()?;
        let [branch_cover, branch_light, far_cover, far_light] = rest.floats()?;
        let wood = rest.floats()?;
        let reach = rest.rows(planes)?;
        let directions = rest.rows(DIRECTIONS)?;
        let trunk = (rest.rows::<8>(trunk)?.iter())
            .map(|piece| [0, 4].map(|end| std::array::from_fn(|i| piece[end + i])))
            .collect();
        let kinds: Vec<_> = (0..kinds)
            .map(|_| {
                let [small, groups, wood, cards] = rest.numbers()?;
                Ok(Kind {
                    tip: rest.floats()?,
                    lacks: rest.floats::<DIRECTIONS>()?.to_vec(),
                    small: rest.rows(small)?,
                    groups: rest.rows(groups)?,
                    wood: rest.rows(wood)?,
                    cards: rest.rows(cards)?,
                })
            })
            .collect::<Result<_, &'static str>>()?;
        let places: Vec<_> = (0..places)
            .map(|_| {
                let [kind] = rest.numbers()?;
                Ok(Place {
                    kind,
                    at: rest.floats()?,
                    along: rest.floats()?,
                    side: rest.floats()?,
                })
            })
            .collect::<Result<_, &'static str>>()?;
        let square = |side: usize| side * side;
        let tree = Self {
            height,
            radius,
            trunk,
            change: BranchChange {
                small: [near, far],
                groups: [least, most],
                pixels,
                fade,
                picture,
            },
            looks: Looks {
                uneven,
                groups: [group_cover, group_light],
                branches: [branch_cover, branch_light],
                far: [far_cover, far_light],
                wood,
                reach,
            },
            directions,
            small: rest.images(4, square(small_side))?,
            small_side,
            groups: rest.images(groups, square(group_side))?,
            group_side,
            branches: rest.images(branches, square(branch_side))?,
            branch_side,
            facing: rest.images(branches, square(branch_side / 2))?,
            far: [
                rest.images(ROWS * SIDES, WIDTH * HEIGHT)?,
                rest.images(ROWS * SIDES, WIDTH * HEIGHT)?,
            ],
            kinds,
            places,
        };
        // The recipe itself is last, for people.
        if rest.0.len() != recipe {
            return Err("the tree has a wrong length");
        }
        tree.check()?;
        Ok(tree)
    }

    /// A shader would read something else instead of what isn't there.
    fn check(&self) -> Result<(), &'static str> {
        let layer = |number: f32, count: usize| number >= 0.0 && (number as usize) < count;
        let fits = self.kinds.iter().all(|kind| {
            // The fourth number of a small card says which plane and which of 4 pictures.
            let small =
                (kind.small.iter()).all(|card| layer(card[3], self.looks.reach.len() / 2 * 4));
            small
                && (1..=CARDS).contains(&kind.cards.len())
                && (kind.groups.iter()).all(|card| layer(card[3], self.groups.len()))
                && (kind.cards.iter()).all(|card| layer(card[3], self.branches.len()))
        });
        if !(1..=MOST_REACHES).contains(&self.looks.reach.len()) {
            return Err("the small cards have too many planes");
        }
        let positive = [
            self.height,
            self.radius,
            self.change.pixels,
            self.change.fade,
        ];
        if self.trunk.is_empty() || self.kinds.is_empty() || self.places.is_empty() {
            Err("the tree has no branches")
        } else if !fits
            || self
                .places
                .iter()
                .any(|place| place.kind >= self.kinds.len())
        {
            Err("a part of the tree is missing")
        } else if positive.iter().any(|number| *number <= 0.0) {
            Err("the tree has a size of 0")
        } else {
            Ok(())
        }
    }

    /// The whole tree from all around.
    pub fn pictures(&self) -> Pictures {
        let [colors, normals] = &self.far;
        let [cover, light] = self.looks.far;
        // Shaders square colours.
        let light = light.max(0.0).sqrt();
        let lit = |part: u8| (f32::from(part) * light).round().min(255.0) as u8;
        let row = |images: &[Image], row: usize, is_color: bool| {
            let sides = &images[row * SIDES..][..SIDES];
            // As many solid pixels as there would be if none was solid only in part.
            let mut solid: Vec<_> = sides.iter().flatten().map(|pixel| pixel[3]).collect();
            let sum: f32 = solid.iter().map(|part| f32::from(*part)).sum();
            solid.sort_unstable_by(|a, b| b.cmp(a));
            let last = ((sum / 255.0) as usize).min(solid.len() - 1);
            let raise = cover * 128.0 / f32::from(solid[last].max(1));
            let mut sheet = vec![[0; 4]; ALL_SIDES * HEIGHT];
            for (number, pixel) in sheet.iter_mut().enumerate() {
                let [x, y] = [number % ALL_SIDES, HEIGHT - 1 - number / ALL_SIDES];
                let raw = sides[x / WIDTH][y * WIDTH + x % WIDTH];
                if raw[3] == 0 {
                    continue;
                }
                let [red, green, blue, cover] = undiluted(raw);
                let cover = (f32::from(cover) * raise).min(255.0) as u8;
                *pixel = if is_color {
                    let [red, green, blue, cover] = for_game([red, green, blue, cover]);
                    [lit(red), lit(green), lit(blue), cover]
                } else {
                    [red, green, blue, cover]
                };
            }
            sheet
        };
        Pictures {
            colors: std::array::from_fn(|number| row(colors, number, true)),
            normals: std::array::from_fn(|number| row(normals, number, false)),
        }
    }
}

/// Screens show a colour as a number to the power of 2.2, and the game squares it.
pub(crate) fn for_game([red, green, blue, cover]: [u8; 4]) -> [u8; 4] {
    let part = |part: u8| ((f32::from(part) / 255.0).powf(1.1) * 255.0).round() as u8;
    [part(red), part(green), part(blue), cover]
}

/// The colour itself, from one that is less where less is covered.
pub(crate) fn undiluted([red, green, blue, cover]: [u8; 4]) -> [u8; 4] {
    let part = |part: u8| (f32::from(part) * 255.0 / f32::from(cover.max(1))).min(255.0) as u8;
    [part(red), part(green), part(blue), cover]
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A file with one kind of branch in two places.
    pub fn file() -> Vec<u8> {
        let mut bytes = b"BRANCH02".to_vec();
        let numbers = |bytes: &mut Vec<u8>, all: &[u32]| {
            bytes.extend(all.iter().flat_map(|number| number.to_le_bytes()));
        };
        let floats = |bytes: &mut Vec<u8>, all: &[f32]| {
            bytes.extend(all.iter().flat_map(|number| number.to_le_bytes()));
        };
        // Recipe, sides and counts.
        numbers(&mut bytes, &[2, 8, 8, 3, 16, 2, 2, 1, 2, 1]);
        let sizes = [5.0, 1.0, 0.4, 1.1, 0.5, 2.0, 12.0, 600.0];
        floats(&mut bytes, &sizes);
        let looks = [0.3, 18.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.25, 0.5, 0.4, 0.3];
        floats(&mut bytes, &looks);
        floats(&mut bytes, &[0.1; 4]);
        floats(&mut bytes, &[0.0, 1.0, 0.0].repeat(DIRECTIONS));
        floats(&mut bytes, &[0.0, 0.0, 0.0, 0.05, 0.0, 5.0, 0.0, 0.01]);
        numbers(&mut bytes, &[1, 2, 1, 3]);
        floats(&mut bytes, &[1.0, 0.0, 0.0, 1.0]);
        floats(&mut bytes, &[0.01; DIRECTIONS]);
        // Small cards, groups, wood and cards for the whole branch.
        floats(&mut bytes, &[0.5; 16]);
        floats(&mut bytes, &[2.0; 32]);
        floats(&mut bytes, &[0.0, 0.0, 0.0, 0.01, 1.0, 0.0, 0.0, 0.01]);
        floats(&mut bytes, &[1.0; 36]);
        for height in [1.0, 2.0] {
            numbers(&mut bytes, &[0]);
            floats(&mut bytes, &[0.0, height, 0.0, 1.0]);
            floats(&mut bytes, &[1.0, 0.0, 0.0, 0.4]);
            floats(&mut bytes, &[0.0, 0.0, 1.0, 0.9]);
        }
        bytes.extend([10, 20, 5, 255].repeat(4 * 64));
        bytes.extend([10, 20, 5, 128].repeat(3 * 64));
        bytes.extend([10, 20, 5, 255].repeat(2 * 256 + 2 * 64));
        for _ in 0..2 * ROWS * SIDES {
            // The first row is at the bottom.
            bytes.extend([50, 100, 25, 128].repeat(WIDTH));
            bytes.extend([0; 4].repeat(WIDTH * (HEIGHT - 1)));
        }
        bytes.extend(b"{}");
        bytes
    }

    #[test]
    fn a_tree_is_read_as_the_lab_writes_it() {
        let tree = BranchedTree::read(&file()).unwrap();
        assert_eq!([tree.height, tree.radius], [5.0, 1.0]);
        assert_eq!(tree.change.groups, [2.0, 12.0]);
        assert_eq!([tree.change.pixels, tree.change.picture], [600.0, 18.0]);
        assert_eq!(tree.trunk[0][1], [0.0, 5.0, 0.0, 0.01]);
        let kind = &tree.kinds[0];
        let counts = [&kind.small, &kind.groups].map(Vec::len);
        assert_eq!((counts, kind.wood.len(), kind.cards.len()), ([1, 2], 1, 3));
        assert_eq!(tree.places[1].at, [0.0, 2.0, 0.0, 1.0]);
        assert_eq!(tree.places[1].side[3], 0.9);
        assert_eq!([tree.groups.len(), tree.facing.len()], [3, 2]);
    }

    #[test]
    fn pictures_stand_upright_and_have_their_full_colour() {
        let tree = BranchedTree::read(&file()).unwrap();
        let pictures = tree.pictures();
        let last = ALL_SIDES * (HEIGHT - 1);
        assert_eq!(pictures.colors[0][0][3], 0);
        // Half covered, so twice the colour that is in the file.
        assert_eq!(pictures.normals[2][last][..3], [99, 199, 49]);
        assert_eq!(for_game([99, 199, 49, 0])[1], 194);
        // A quarter of the light is half of its root.
        assert_eq!(pictures.colors[2][last][1], 97);
        assert!(pictures.colors[2][last][3] >= 128);
    }

    #[test]
    fn broken_trees_are_refused() {
        let file = file();
        assert!(BranchedTree::read(b"TWIGS 01").is_err());
        for length in [20, 100, 1000, file.len() - 1] {
            assert!(BranchedTree::read(&file[..length]).is_err(), "{length}");
        }
        let mut tree = BranchedTree::read(&file).unwrap();
        tree.places[0].kind = 1;
        assert!(tree.check().is_err());
        tree.places[0].kind = 0;
        tree.kinds[0].groups[0][3] = 3.0;
        assert!(tree.check().is_err());
    }
}
