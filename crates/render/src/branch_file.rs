//! The file with a tree whose branches are shared: every kind of branch is in it once,
//! together with all the places on the tree where it grows. `tools/baker` writes it for
//! the models of the forest, and `treeForGame` in `tools/twig_lab/index.html` for trees
//! from the lab.

use crate::{
    impostor::{ALL_SIDES, HEIGHT, Pictures, ROWS, SIDES, WIDTH},
    tree_file::{Rest, mesh_bytes},
    trees::TreeMesh,
};

pub type Image = Vec<[u8; 4]>;

/// From how many directions it was measured what a simple branch lacks. Must match
/// branches.wgsl and choose_branches.wgsl.
pub const DIRECTIONS: usize = 49;
/// A whole branch is at most this many cards.
pub const CARDS: usize = 3;
/// Two for every plane of small cards. Must match branches.wgsl.
pub(crate) const MOST_REACHES: usize = 6;

/// The first bytes, with a version at the end: from the lab, and from the baker.
const FROM_LAB: &[u8; 8] = b"BRANCH02";
const FROM_BAKER: &[u8; 8] = b"BRANCH04";

/// One tree. A branch grows along x from the origin, with y up. Images are like those in
/// [`crate::Materials`]: the square root of the colour, and how solid it is.
#[derive(Clone, Debug, PartialEq)]
pub struct BranchedTree {
    /// Metres.
    pub height: f32,
    /// Of the widest part, from the trunk.
    pub radius: f32,
    /// From the foot up: x, y, z and the radius, for both ends of every piece.
    pub trunk: Vec<[[f32; 4]; 2]>,
    /// For a model of the forest instead: all of it that isn't a living branch, made of
    /// the materials of its species.
    pub model: Option<TreeMesh>,
    pub change: BranchChange,
    pub kinds: Vec<Kind>,
    pub places: Vec<Place>,
    pub looks: Looks,
    /// Towards the camera, for every number in `Kind::lacks`.
    pub directions: Vec<[f32; 3]>,
    /// The twigs on small cards. Not used for models of the forest.
    pub small: Vec<Image>,
    pub small_side: usize,
    /// Of groups of twigs.
    pub groups: Vec<Image>,
    pub group_side: usize,
    pub sprays: Vec<Image>,
    pub spray_side: usize,
    /// Of whole branches: two for every kind.
    pub branches: Vec<Image>,
    pub branch_side: usize,
    /// Which way what is on those faces, half as large. 0 to 255 for -2 to 2.
    pub facing: Vec<Image>,
    /// The whole tree from all around.
    pub far: Pictures,
}

/// When branches change from one level of detail to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BranchChange {
    /// Between these distances from the camera, in metres, small cards change to groups.
    pub small: [f32; 2],
    /// Between these, groups change to sprays. Only for trees that have those.
    pub sprays: [f32; 2],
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
pub struct Looks {
    /// How much more small cards go from dark to light, at most.
    pub uneven: f32,
    /// How solid and how bright groups are, and whole branches.
    pub groups: [f32; 2],
    pub branches: [f32; 2],
    /// What wood reflects, from 0 to 1. Models of the forest have bark on top of that.
    pub wood: [f32; 3],
    /// How far small cards reach to the left and right, for both pictures of each plane.
    pub reach: Vec<[f32; 2]>,
}

/// Numbers as the shaders read them: see branches.wgsl.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kind {
    /// Where the branch ends, and how long it is.
    pub tip: [f32; 4],
    /// Square metres that whole branches don't show, from every direction.
    pub lacks: Vec<f32>,
    pub small: Vec<[f32; 16]>,
    /// The corner where it begins and its picture, then along it, across it, and up from
    /// it. The last number is what its colour is multiplied with.
    pub groups: Vec<[f32; 16]>,
    /// The same, for flat pictures of about 1 m with everything on a twig. Trees from the
    /// lab have none, and neither have trees whose groups are that large.
    pub sprays: Vec<[f32; 16]>,
    /// Both ends of a piece, with their radius.
    pub wood: Vec<[f32; 8]>,
    /// So many of those are the branch itself. The rest is also in the pictures of sprays.
    pub limb: usize,
    /// The corner where it begins and its picture, along it, and across it. The last
    /// numbers of those say from where to where in the picture it goes.
    pub cards: Vec<[f32; 12]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub kind: usize,
    /// Where it begins, and its size.
    pub at: [f32; 4],
    /// Along it, and how much light there is where it begins.
    pub along: [f32; 4],
    /// To its side, and how much light there is at its tip.
    pub side: [f32; 4],
}

impl BranchedTree {
    pub fn write(&self) -> Vec<u8> {
        let mut bytes = FROM_BAKER.to_vec();
        let numbers = |bytes: &mut Vec<u8>, all: &[usize]| {
            bytes.extend((all.iter()).flat_map(|number| (*number as u32).to_le_bytes()));
        };
        let floats = |bytes: &mut Vec<u8>, all: &[f32]| {
            bytes.extend(all.iter().flat_map(|number| number.to_le_bytes()));
        };
        let looks = &self.looks;
        let change = &self.change;
        let counts = [
            0,
            self.small_side,
            self.group_side,
            self.groups.len(),
            self.branch_side,
            self.branches.len(),
            looks.reach.len(),
            self.kinds.len(),
            self.places.len(),
            self.trunk.len(),
        ];
        numbers(&mut bytes, &counts);
        numbers(&mut bytes, &[self.sprays.len(), self.spray_side]);
        floats(&mut bytes, &change.sprays);
        floats(&mut bytes, &[self.height, self.radius]);
        floats(&mut bytes, &change.small);
        floats(&mut bytes, &[looks.uneven]);
        floats(&mut bytes, &change.groups);
        floats(&mut bytes, &[change.pixels, change.fade, change.picture]);
        for look in [&looks.groups[..], &looks.branches, &[1.0; 2], &looks.wood] {
            floats(&mut bytes, look);
        }
        floats(&mut bytes, looks.reach.as_flattened());
        floats(&mut bytes, self.directions.as_flattened());
        floats(&mut bytes, self.trunk.as_flattened().as_flattened());
        for kind in &self.kinds {
            let parts = [&kind.small, &kind.groups].map(Vec::len);
            numbers(&mut bytes, &parts);
            numbers(&mut bytes, &[kind.wood.len(), kind.cards.len()]);
            numbers(&mut bytes, &[kind.sprays.len(), kind.limb]);
            floats(&mut bytes, &kind.tip);
            floats(&mut bytes, &kind.lacks);
            floats(&mut bytes, kind.small.as_flattened());
            floats(&mut bytes, kind.groups.as_flattened());
            floats(&mut bytes, kind.sprays.as_flattened());
            floats(&mut bytes, kind.wood.as_flattened());
            floats(&mut bytes, kind.cards.as_flattened());
        }
        for place in &self.places {
            numbers(&mut bytes, &[place.kind]);
            for part in [place.at, place.along, place.side] {
                floats(&mut bytes, &part);
            }
        }
        let far = self.far.colors.iter().chain(&self.far.normals);
        let images = (self.small.iter().chain(&self.groups).chain(&self.sprays))
            .chain(&self.branches)
            .chain(&self.facing)
            .chain(far);
        for image in images {
            bytes.extend(image.as_flattened());
        }
        numbers(&mut bytes, &[usize::from(self.model.is_some())]);
        if let Some(mesh) = &self.model {
            bytes.extend(mesh_bytes(mesh));
        }
        bytes
    }

    pub fn read(bytes: &[u8]) -> Result<Self, &'static str> {
        let mut rest = Rest(bytes);
        let start = rest.take(FROM_LAB.len())?;
        let is_from_lab = start == FROM_LAB;
        if !is_from_lab && start != FROM_BAKER {
            return Err("not a tree from this version of the twig lab or the baker");
        }
        let [recipe, small_side, group_side, groups, branch_side] = rest.numbers()?;
        let [branches, planes, kinds, places, trunk] = rest.numbers()?;
        let ([sprays, spray_side], spray_change) = if is_from_lab {
            ([0, 8], [0.0; 2])
        } else {
            (rest.numbers()?, rest.floats()?)
        };
        let sides = [small_side, group_side, branch_side, spray_side];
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
        let wood: [f32; 3] = rest.floats()?;
        let reach = rest.rows(planes)?;
        let directions = rest.rows(DIRECTIONS)?;
        let trunk = (rest.rows::<8>(trunk)?.iter())
            .map(|piece| [0, 4].map(|end| std::array::from_fn(|i| piece[end + i])))
            .collect();
        let mut kinds: Vec<_> = (0..kinds)
            .map(|_| {
                let [small, groups, wood, cards] = rest.numbers()?;
                let [sprays, limb] = if is_from_lab {
                    [0, wood]
                } else {
                    rest.numbers()?
                };
                Ok(Kind {
                    tip: rest.floats()?,
                    lacks: rest.floats::<DIRECTIONS>()?.to_vec(),
                    small: rest.rows(small)?,
                    groups: rest.rows(groups)?,
                    sprays: rest.rows(sprays)?,
                    wood: rest.rows(wood)?,
                    limb,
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
        let small = rest.images(4, square(small_side))?;
        let mut groups = rest.images(groups, square(group_side))?;
        let sprays = rest.images(sprays, square(spray_side))?;
        let mut branches_seen = rest.images(branches, square(branch_side))?;
        let mut facing = rest.images(branches, square(branch_side / 2))?;
        let far_pictures = if is_from_lab {
            let colors = rest.images(ROWS * SIDES, WIDTH * HEIGHT)?;
            let normals = rest.images(ROWS * SIDES, WIDTH * HEIGHT)?;
            lab_pictures([&colors, &normals], [far_cover, far_light])
        } else {
            let mut rows = || rest.images(ROWS, ALL_SIDES * HEIGHT);
            let [colors, normals] = [rows()?, rows()?].map(|rows| rows.try_into().ok());
            let (colors, normals) = colors.zip(normals).ok_or("the tree has no pictures")?;
            Pictures { colors, normals }
        };
        if is_from_lab {
            // The lab has every colour times how solid it is, and as a screen shows it.
            for pixel in (groups.iter_mut().chain(&mut branches_seen)).flatten() {
                *pixel = for_game(undiluted(*pixel));
            }
            for pixel in facing.iter_mut().flatten() {
                *pixel = undiluted(*pixel);
            }
            // It has nothing in this place.
            for card in kinds
                .iter_mut()
                .flat_map(|kind: &mut Kind| &mut kind.groups)
            {
                card[15] = 1.0;
            }
        }
        let model = if is_from_lab || rest.numbers::<1>()? == [0] {
            None
        } else {
            Some(rest.mesh()?)
        };
        let tree = Self {
            height,
            radius,
            trunk,
            model,
            change: BranchChange {
                small: [near, far],
                sprays: spray_change,
                groups: [least, most],
                pixels,
                fade,
                picture,
            },
            looks: Looks {
                uneven,
                groups: [group_cover, group_light],
                branches: [branch_cover, branch_light],
                wood: if is_from_lab {
                    wood.map(|part| part.powf(2.2))
                } else {
                    wood
                },
                reach,
            },
            directions,
            small,
            small_side,
            groups,
            group_side,
            sprays,
            spray_side,
            branches: branches_seen,
            branch_side,
            facing,
            far: far_pictures,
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
                && (kind.sprays.iter()).all(|card| layer(card[3], self.sprays.len()))
                && kind.limb <= kind.wood.len()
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
        let has_trunk = !self.trunk.is_empty() || self.model.is_some();
        if !has_trunk || self.kinds.is_empty() || self.places.is_empty() {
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
}

/// The whole tree from all around, given what the lab has photographed: colours and
/// directions. `cover` and `light` are how solid and how bright to make it.
fn lab_pictures([colors, normals]: [&[Image]; 2], [cover, light]: [f32; 2]) -> Pictures {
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

/// Screens show a colour as a number to the power of 2.2, and the game squares it.
fn for_game([red, green, blue, cover]: [u8; 4]) -> [u8; 4] {
    let part = |part: u8| ((f32::from(part) / 255.0).powf(1.1) * 255.0).round() as u8;
    [part(red), part(green), part(blue), cover]
}

/// The colour itself, from one that is less where less is covered.
fn undiluted([red, green, blue, cover]: [u8; 4]) -> [u8; 4] {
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
        let pictures = &tree.far;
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
    fn a_tree_from_the_baker_survives_being_written_and_read() {
        let mut tree = BranchedTree::read(&file()).unwrap();
        assert_eq!(tree.kinds[0].groups[1][15], 1.0);
        for model in [None, Some(TreeMesh::default())] {
            tree.model = model;
            let bytes = tree.write();
            assert_eq!(BranchedTree::read(&bytes).as_ref(), Ok(&tree));
            assert!(BranchedTree::read(&bytes[..bytes.len() - 1]).is_err());
        }
        tree.sprays = vec![vec![[1, 2, 3, 4]; 64]];
        tree.kinds[0].sprays = vec![[0.0; 16]];
        tree.change.sprays = [1.0, 2.0];
        assert_eq!(BranchedTree::read(&tree.write()).as_ref(), Ok(&tree));
        // There is no second picture, and no second piece of wood.
        let mut broken = tree.clone();
        broken.kinds[0].sprays[0][3] = 1.0;
        assert!(BranchedTree::read(&broken.write()).is_err());
        tree.kinds[0].limb = 2;
        assert!(BranchedTree::read(&tree.write()).is_err());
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
