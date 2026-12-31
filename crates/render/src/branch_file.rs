//! The file with trees whose branches are shared: every kind of branch is in it once,
//! together with all the places on the trees where it grows. `tools/baker` writes it for
//! the models of the forest, and `treeForGame` in `tools/twig_lab/index.html` for trees
//! from the lab.

use crate::{
    impostor::{ALL_SIDES, HEIGHT, Pictures, ROWS, SIDES, WIDTH},
    lying,
    mesh::TreeMesh,
    pixels::Image,
    tree_file::{Rest, image_bytes, mesh_bytes},
};

/// From how many directions it was measured what a simple branch lacks. Must match
/// branches.wgsl and choose_branches.wgsl.
pub const DIRECTIONS: usize = 49;
/// A whole branch is at most this many cards.
pub const CARDS: usize = 4;
/// Two for every plane of small cards. Must match branches.wgsl.
pub(crate) const MOST_REACHES: usize = 6;

/// At most this many trees share their branches. Must match `models` in branch_data.wgsl.
pub const MOST_SHARING: usize = 16;
/// Every GPU can have so many pictures on top of each other.
const MOST_LAYERS: usize = 256;

/// The first bytes, with a version at the end: from the lab, and from the baker.
const FROM_LAB: &[u8; 8] = b"BRANCH03";
const FROM_BAKER: &[u8; 8] = b"BRANCH08";
/// Before groups and sprays had pictures of how things on them lie.
const LAB_WITHOUT_LYING: &[u8; 8] = b"BRANCH02";
const WITHOUT_LYING: &[u8; 8] = b"BRANCH07";
/// From the baker before its pictures were compressed.
const RAW_PICTURES: &[u8; 8] = b"BRANCH06";
/// Before there were tufts, too. Everything else is the same.
const WITHOUT_TUFTS: &[u8; 8] = b"BRANCH05";

/// Trees that share their branches, and those. A branch grows along x from the origin, with
/// y up. Images are like those in [`crate::Materials`]: the square root of the colour, and
/// how solid it is.
#[derive(Clone, Debug, PartialEq)]
pub struct BranchedTrees {
    pub trees: Vec<BranchedTree>,
    pub change: BranchChange,
    pub kinds: Vec<Kind>,
    /// What `Kind::twigs` places on branches.
    pub twigs: Vec<Twig>,
    pub looks: Looks,
    /// The same for every species that was added: see [`Self::with`]. Files have only one.
    pub other_looks: Vec<Looks>,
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
    /// How everything on those lies, half as large: see lying.rs.
    pub facing: Vec<Image>,
    /// The same for groups, and for the first sprays, which show twigs. Or none, from older
    /// files and for twigs that aren't from the lab.
    pub group_facing: Vec<Image>,
    pub spray_facing: Vec<Image>,
}

/// One of them: all that it doesn't share.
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
    pub places: Vec<Place>,
    /// What grows on its wood, in the order of [`Tuft::order`].
    pub tufts: Vec<Tuft>,
    /// The whole tree from all around.
    pub far: Pictures,
}

/// Something that grows on the wood of a tree where it is damp or high enough, on one card. All
/// places are on the tree. The same model does for dry and for wet places, because every
/// tree draws only the tufts that suit its own: see [`crate::Forest::tufts`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tuft {
    /// The middle of the side where it is attached.
    pub at: [f32; 3],
    /// Which of [`BranchedTrees::sprays`] it shows.
    pub picture: usize,
    /// To its other side, as long as it is in the dampest places.
    pub along: [f32; 3],
    /// How damp a place has to be for it, from 0 to 1. Or how high above the sea, if it
    /// `needs_height`: between the two of [`crate::Forest::high`].
    pub from: f32,
    pub needs_height: bool,
    /// Across it, as wide as it is.
    pub across: [f32; 3],
    /// How much of the sky's light reaches it.
    pub light: f32,
    /// How many metres out along a living branch it is, and at which moment that moves.
    /// Dead wood is stiff.
    pub out: f32,
    pub moment: f32,
    /// 0 if light meets it as if it hung down, and 1 if it lies on top.
    pub flat: f32,
    /// What its colour is multiplied with. More than 0.
    pub bright: f32,
    /// Whether it is a part of something wrapped around wood. Others are smaller where it is
    /// only just damp enough for them. These would leave gaps between them.
    pub is_wrapped: bool,
}

impl Tuft {
    /// The order of the tufts of a tree, and what the file and the shaders have instead of
    /// `from`. All that need height come first, with numbers below 0.
    pub fn order(&self) -> f32 {
        self.from - if self.needs_height { 2.0 } else { 0.0 }
    }

    /// As the file has it, and the shaders.
    pub(crate) fn row(&self) -> [f32; 16] {
        let ([x, y, z], [a, b, c], [d, e, f]) = (self.at, self.along, self.across);
        [
            x,
            y,
            z,
            self.picture as f32,
            a,
            b,
            c,
            self.order(),
            d,
            e,
            f,
            self.light,
            self.out,
            self.moment,
            self.flat,
            // Below 0 for those that are wrapped.
            if self.is_wrapped {
                -self.bright
            } else {
                self.bright
            },
        ]
    }

    fn from_row(row: [f32; 16]) -> Self {
        let three = |at: usize| [row[at], row[at + 1], row[at + 2]];
        Self {
            at: three(0),
            picture: row[3].max(0.0) as usize,
            along: three(4),
            from: if row[7] < 0.0 { row[7] + 2.0 } else { row[7] },
            needs_height: row[7] < 0.0,
            across: three(8),
            light: row[11],
            out: row[12],
            moment: row[13],
            flat: row[14],
            bright: row[15].abs(),
            is_wrapped: row[15] < 0.0,
        }
    }
}

/// When branches change from one level of detail to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BranchChange {
    /// Between these distances from the camera, in metres, small cards change to groups.
    pub small: [f32; 2],
    /// Between these, groups change to sprays. Only for trees that have those.
    pub sprays: [f32; 2],
    /// Closer than the first number a branch is always groups, and further away than the
    /// second never. Those longer than 4 m have a longer second one.
    pub groups: [f32; 2],
    /// Where trees stand as crowded as they get, a branch is never groups further away than
    /// this. See [`Standing::crowded`]. Files don't have it: [`ANYWHERE`].
    pub crowded: f32,
    /// In between, a branch becomes groups where so many pixels would appear, in a
    /// picture 1080 pixels tall. Less is clearer, and takes longer.
    pub pixels: f32,
    /// Over which part of the distance it fades.
    pub fade: f32,
    /// Trees are one picture from this many metres on, or from this many times their height
    /// if that is further away.
    pub picture: f32,
    pub picture_heights: f32,
}

/// Metres, for [`BranchChange::crowded`]: it makes no difference how trees stand.
pub const ANYWHERE: f32 = 1e9;

/// What is different about the place where one tree stands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Standing {
    /// How much damper it is than [`crate::Forest::tufts`] says, and less than 0 if it is
    /// drier.
    pub damper: f32,
    /// From 0, where trees show all their detail, to 1, where they stand so close that
    /// [`BranchChange::crowded`] is the limit.
    pub crowded: f32,
}

impl Standing {
    /// As `standing` in choose_branches.wgsl reads it.
    pub(crate) fn packed(self) -> u32 {
        let part = |part: f32| (part.clamp(-1.0, 1.0) * 32767.0).round() as i16 as u16;
        u32::from(part(self.damper)) | u32::from(part(self.crowded)) << 16
    }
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
    /// What the colour of dying needles is multiplied with, before it gets squared.
    pub withered: [f32; 3],
    /// How far small cards reach to the left and right, for both pictures of each plane.
    pub reach: Vec<[f32; 2]>,
    /// Which of the materials the bark of wood is. Files don't have it: [`YOUNG_BARK`].
    pub bark: usize,
    /// The first of [`BranchedTrees::small`] for this species. Files don't have it: 0.
    pub first_small: usize,
}

/// The number of young bark among the materials of a species, as in the baker's trees.rs.
pub const YOUNG_BARK: usize = 1;

/// Numbers as the shaders read them: see branches.wgsl.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kind {
    /// 0 for the species with [`BranchedTrees::looks`], and then those of `other_looks`.
    pub species: usize,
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
    /// Twigs that other kinds have too, instead of `small` and `groups`. `sprays` has a
    /// picture of each.
    pub twigs: Vec<TwigPlace>,
    /// The corner where it begins and its picture, along it, and across it. The last
    /// numbers of those say from where to where in the picture it goes.
    pub cards: Vec<[f32; 12]>,
}

/// A twig, like a [`Kind`] of its own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Twig {
    pub small: Vec<[f32; 16]>,
    pub groups: Vec<[f32; 16]>,
    /// The pictures of sprays have this too.
    pub wood: Vec<[f32; 8]>,
}

/// Where a twig is on a kind of branch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TwigPlace {
    pub twig: usize,
    /// Where it begins, and its size.
    pub at: [f32; 4],
    /// Along it, and what its colour is multiplied with.
    pub along: [f32; 4],
    /// To its side, and the radius of what it grows from: its wood is never thicker.
    pub side: [f32; 4],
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
    /// Which part of its needles is dying, where it begins and from 0.6 of it on.
    pub brown: [f32; 2],
}

fn numbers(bytes: &mut Vec<u8>, all: &[usize]) {
    bytes.extend((all.iter()).flat_map(|number| (*number as u32).to_le_bytes()));
}

fn floats(bytes: &mut Vec<u8>, all: &[f32]) {
    bytes.extend(all.iter().flat_map(|number| number.to_le_bytes()));
}

/// How the pictures of a file are stored.
type ReadImage<'a> = fn(&mut Rest<'a>, [usize; 2]) -> Result<Image, &'static str>;

impl BranchedTrees {
    /// Pictures lose a little by being compressed.
    pub fn write(&self) -> Vec<u8> {
        assert!(self.other_looks.is_empty(), "a file has only one species");
        let mut bytes = FROM_BAKER.to_vec();
        let (looks, change) = (&self.looks, &self.change);
        let sides = [
            self.small_side,
            self.group_side,
            self.spray_side,
            self.branch_side,
        ];
        let counts = [
            self.groups.len(),
            self.sprays.len(),
            self.branches.len(),
            looks.reach.len(),
            self.kinds.len(),
            self.twigs.len(),
            self.trees.len(),
        ];
        numbers(&mut bytes, &sides);
        numbers(&mut bytes, &counts);
        numbers(
            &mut bytes,
            &[self.group_facing.len(), self.spray_facing.len()],
        );
        for pair in [change.small, change.sprays, change.groups] {
            floats(&mut bytes, &pair);
        }
        floats(&mut bytes, &[change.pixels, change.fade]);
        floats(&mut bytes, &[change.picture, change.picture_heights]);
        floats(&mut bytes, &[looks.uneven]);
        for look in [&looks.groups[..], &looks.branches, &looks.wood] {
            floats(&mut bytes, look);
        }
        floats(&mut bytes, &looks.withered);
        floats(&mut bytes, looks.reach.as_flattened());
        floats(&mut bytes, self.directions.as_flattened());
        for kind in &self.kinds {
            let parts = [&kind.small, &kind.groups, &kind.sprays].map(Vec::len);
            numbers(&mut bytes, &parts);
            let parts = [kind.wood.len(), kind.twigs.len(), kind.cards.len()];
            numbers(&mut bytes, &parts);
            floats(&mut bytes, &kind.tip);
            floats(&mut bytes, &kind.lacks);
            for cards in [&kind.small, &kind.groups, &kind.sprays] {
                floats(&mut bytes, cards.as_flattened());
            }
            floats(&mut bytes, kind.wood.as_flattened());
            for place in &kind.twigs {
                numbers(&mut bytes, &[place.twig]);
                for part in [place.at, place.along, place.side] {
                    floats(&mut bytes, &part);
                }
            }
            floats(&mut bytes, kind.cards.as_flattened());
        }
        for twig in &self.twigs {
            let parts = [twig.small.len(), twig.groups.len(), twig.wood.len()];
            numbers(&mut bytes, &parts);
            floats(&mut bytes, twig.small.as_flattened());
            floats(&mut bytes, twig.groups.as_flattened());
            floats(&mut bytes, twig.wood.as_flattened());
        }
        let images = [
            (&self.small, self.small_side),
            (&self.groups, self.group_side),
            (&self.sprays, self.spray_side),
            (&self.branches, self.branch_side),
            (&self.facing, self.branch_side / 2),
            (&self.group_facing, self.group_side / 2),
            (&self.spray_facing, self.spray_side / 2),
        ];
        for (images, side) in images {
            for image in images {
                bytes.extend(image_bytes(image, side));
            }
        }
        for tree in &self.trees {
            floats(&mut bytes, &[tree.height, tree.radius]);
            let has_model = usize::from(tree.model.is_some());
            numbers(
                &mut bytes,
                &[
                    tree.trunk.len(),
                    tree.places.len(),
                    has_model,
                    tree.tufts.len(),
                ],
            );
            floats(&mut bytes, tree.trunk.as_flattened().as_flattened());
            for place in &tree.places {
                numbers(&mut bytes, &[place.kind]);
                for part in [place.at, place.along, place.side] {
                    floats(&mut bytes, &part);
                }
                floats(&mut bytes, &place.brown);
            }
            for tuft in &tree.tufts {
                floats(&mut bytes, &tuft.row());
            }
            for image in tree.far.colors.iter().chain(&tree.far.normals) {
                bytes.extend(image_bytes(image, ALL_SIDES));
            }
            if let Some(mesh) = &tree.model {
                bytes.extend(mesh_bytes(mesh));
            }
        }
        bytes
    }

    pub fn read(bytes: &[u8]) -> Result<Self, &'static str> {
        let mut rest = Rest(bytes);
        let start = rest.take(FROM_LAB.len())?;
        let trees = if start == FROM_LAB {
            Self::from_lab(&mut rest, true)?
        } else if start == LAB_WITHOUT_LYING {
            Self::from_lab(&mut rest, false)?
        } else if start == FROM_BAKER {
            Self::from_baker(&mut rest, 8, Rest::image)?
        } else if start == WITHOUT_LYING {
            Self::from_baker(&mut rest, 7, Rest::image)?
        } else if start == RAW_PICTURES {
            Self::from_baker(&mut rest, 6, Rest::raw_image)?
        } else if start == WITHOUT_TUFTS {
            Self::from_baker(&mut rest, 5, Rest::raw_image)?
        } else {
            return Err("not a tree from this version of the twig lab or the baker");
        };
        if !rest.0.is_empty() {
            return Err("the tree has a wrong length");
        }
        trees.check()?;
        Ok(trees)
    }

    /// Only one of the trees, with the branches it has.
    pub fn only(mut self, number: usize) -> Self {
        let mut tree = self.trees.swap_remove(number);
        let mut numbers = vec![None; self.kinds.len()];
        let mut kinds = Vec::new();
        let (mut branches, mut facing) = (Vec::new(), Vec::new());
        // Two cards of a branch can show parts of the same picture.
        let mut pictures = vec![None; self.branches.len()];
        for place in &mut tree.places {
            place.kind = *numbers[place.kind].get_or_insert_with(|| {
                let mut kind = std::mem::take(&mut self.kinds[place.kind]);
                for card in &mut kind.cards {
                    let picture = card[3] as usize;
                    card[3] = *pictures[picture].get_or_insert_with(|| {
                        branches.push(std::mem::take(&mut self.branches[picture]));
                        facing.push(std::mem::take(&mut self.facing[picture]));
                        (branches.len() - 1) as f32
                    });
                }
                kinds.push(kind);
                kinds.len() - 1
            });
        }
        (self.kinds, self.branches, self.facing) = (kinds, branches, facing);
        self.trees = vec![tree];
        self
    }

    /// Adds the trees of another species. Their numbers follow those of the trees here, and
    /// they change from one level of detail to the next as those do.
    pub fn with(mut self, mut other: Self) -> Result<Self, &'static str> {
        let sides = |one: &Self| {
            [
                one.small_side,
                one.group_side,
                one.spray_side,
                one.branch_side,
            ]
        };
        if sides(&self) != sides(&other) || self.directions != other.directions {
            return Err("the pictures of the species have different sizes");
        }
        let has_lying = |one: &Self| one.group_facing.len() == one.groups.len();
        if !has_lying(&self) || !has_lying(&other) || !other.other_looks.is_empty() {
            return Err("a species comes from an older file");
        }
        let [kinds, twigs] = [self.kinds.len(), self.twigs.len()];
        let [groups, branches] = [self.groups.len(), self.branches.len()].map(|count| count as f32);
        let species = self.other_looks.len() + 1;
        // Only the first sprays have a second picture that says how things lie, so those of
        // both species come first. The rest are tufts, which are often the same for both.
        let [own, more] = [self.spray_facing.len(), other.spray_facing.len()];
        let mut tufts = self.sprays.split_off(own);
        let new_tufts = other.sprays.split_off(more);
        let mut tuft_numbers = Vec::new();
        for picture in new_tufts {
            let same = tufts.iter().position(|tuft| *tuft == picture);
            tuft_numbers.push(own + more + same.unwrap_or(tufts.len()));
            if same.is_none() {
                tufts.push(picture);
            }
        }
        for tuft in self.trees.iter_mut().flat_map(|tree| &mut tree.tufts) {
            if tuft.picture >= own {
                tuft.picture += more;
            }
        }
        for tuft in other.trees.iter_mut().flat_map(|tree| &mut tree.tufts) {
            tuft.picture = if tuft.picture < more {
                own + tuft.picture
            } else {
                tuft_numbers[tuft.picture - more]
            };
        }
        for kind in &mut other.kinds {
            kind.species = species;
            kind.groups.iter_mut().for_each(|card| card[3] += groups);
            kind.sprays
                .iter_mut()
                .for_each(|card| card[3] += own as f32);
            kind.cards.iter_mut().for_each(|card| card[3] += branches);
            kind.twigs.iter_mut().for_each(|place| place.twig += twigs);
        }
        for twig in &mut other.twigs {
            twig.groups.iter_mut().for_each(|card| card[3] += groups);
        }
        for place in other.trees.iter_mut().flat_map(|tree| &mut tree.places) {
            place.kind += kinds;
        }
        other.looks.first_small = self.small.len();
        self.other_looks.push(other.looks);
        self.trees.extend(other.trees);
        self.kinds.extend(other.kinds);
        self.twigs.extend(other.twigs);
        for (own, more) in [
            (&mut self.small, other.small),
            (&mut self.groups, other.groups),
            (&mut self.group_facing, other.group_facing),
            (&mut self.sprays, other.sprays),
            (&mut self.spray_facing, other.spray_facing),
            (&mut self.branches, other.branches),
            (&mut self.facing, other.facing),
        ] {
            own.extend(more);
        }
        self.sprays.extend(tufts);
        if self.branches.len().max(self.sprays.len()) > MOST_LAYERS {
            return Err("the species have too many pictures together");
        }
        self.check()?;
        Ok(self)
    }

    fn from_baker<'a>(
        rest: &mut Rest<'a>,
        version: u32,
        image: ReadImage<'a>,
    ) -> Result<Self, &'static str> {
        let has_tufts = version > 5;
        let has_lying = version > 7;
        let images = |rest: &mut Rest<'a>, count: usize, size: [usize; 2]| {
            (0..count)
                .map(|_| image(rest, size))
                .collect::<Result<Vec<_>, _>>()
        };
        let sides = rest.numbers()?;
        check_sides(&sides)?;
        let [small_side, group_side, spray_side, branch_side] = sides;
        let [groups, sprays, branches, planes, kinds, twigs, trees] = rest.numbers()?;
        let lying = if has_lying { rest.numbers()? } else { [0; 2] };
        let change = BranchChange {
            small: rest.floats()?,
            sprays: rest.floats()?,
            groups: rest.floats()?,
            crowded: ANYWHERE,
            pixels: rest.float()?,
            fade: rest.float()?,
            picture: rest.float()?,
            picture_heights: rest.float()?,
        };
        let looks = Looks {
            uneven: rest.float()?,
            groups: rest.floats()?,
            branches: rest.floats()?,
            wood: rest.floats()?,
            withered: rest.floats()?,
            reach: rest.rows(planes)?,
            bark: YOUNG_BARK,
            first_small: 0,
        };
        let directions = rest.rows(DIRECTIONS)?;
        let kinds = (0..kinds)
            .map(|_| {
                let [small, groups, sprays, wood, twigs, cards] = rest.numbers()?;
                Ok(Kind {
                    species: 0,
                    tip: rest.floats()?,
                    lacks: rest.floats::<DIRECTIONS>()?.to_vec(),
                    small: rest.rows(small)?,
                    groups: rest.rows(groups)?,
                    sprays: rest.rows(sprays)?,
                    wood: rest.rows(wood)?,
                    twigs: (0..twigs)
                        .map(|_| {
                            let [twig] = rest.numbers()?;
                            Ok(TwigPlace {
                                twig,
                                at: rest.floats()?,
                                along: rest.floats()?,
                                side: rest.floats()?,
                            })
                        })
                        .collect::<Result<_, &'static str>>()?,
                    cards: rest.rows(cards)?,
                })
            })
            .collect::<Result<_, &'static str>>()?;
        let twigs = (0..twigs)
            .map(|_| {
                let [small, groups, wood] = rest.numbers()?;
                Ok(Twig {
                    small: rest.rows(small)?,
                    groups: rest.rows(groups)?,
                    wood: rest.rows(wood)?,
                })
            })
            .collect::<Result<_, &'static str>>()?;
        let small = images(rest, 4, [small_side; 2])?;
        let groups = images(rest, groups, [group_side; 2])?;
        let sprays = images(rest, sprays, [spray_side; 2])?;
        let pictures = images(rest, branches, [branch_side; 2])?;
        let mut facing = images(rest, branches, [branch_side / 2; 2])?;
        if !has_lying {
            only_leaning(&mut facing);
        }
        let group_facing = images(rest, lying[0], [group_side / 2; 2])?;
        let spray_facing = images(rest, lying[1], [spray_side / 2; 2])?;
        let trees = (0..trees)
            .map(|_| {
                let [height, radius] = rest.floats()?;
                let [trunk, places, has_model] = rest.numbers()?;
                let tufts = if has_tufts { rest.numbers()? } else { [0] };
                let trunk = pieces(&rest.rows(trunk)?);
                let places = (0..places)
                    .map(|_| rest.place(true))
                    .collect::<Result<_, _>>()?;
                let tufts = rest.rows(tufts[0])?.into_iter().map(Tuft::from_row);
                let tufts = tufts.collect();
                let mut rows = || images(rest, ROWS, [ALL_SIDES, HEIGHT]);
                let [colors, normals] = [rows()?, rows()?].map(|rows| rows.try_into().ok());
                let (colors, normals) = colors.zip(normals).ok_or("a tree has no pictures")?;
                Ok(BranchedTree {
                    height,
                    radius,
                    trunk,
                    places,
                    tufts,
                    far: Pictures { colors, normals },
                    model: if has_model > 0 {
                        Some(rest.mesh()?)
                    } else {
                        None
                    },
                })
            })
            .collect::<Result<_, &'static str>>()?;
        Ok(Self {
            trees,
            change,
            kinds,
            twigs,
            looks,
            other_looks: Vec::new(),
            directions,
            small,
            small_side,
            groups,
            group_side,
            sprays,
            spray_side,
            branches: pictures,
            branch_side,
            facing,
            group_facing,
            spray_facing,
        })
    }

    /// One tree, with branches of its own.
    fn from_lab(rest: &mut Rest, has_lying: bool) -> Result<Self, &'static str> {
        let [recipe, small_side, group_side, groups, branch_side] = rest.numbers()?;
        let [branches, planes, kinds, places, trunk] = rest.numbers()?;
        check_sides(&[small_side, group_side, branch_side])?;
        let [height, radius, near, far, uneven, least, most, pixels] = rest.floats()?;
        let [fade, picture, group_cover, group_light] = rest.floats()?;
        let [branch_cover, branch_light, far_cover, far_light] = rest.floats()?;
        let wood: [f32; 3] = rest.floats()?;
        let reach = rest.rows(planes)?;
        let directions = rest.rows(DIRECTIONS)?;
        let trunk = pieces(&rest.rows(trunk)?);
        let kinds = (0..kinds)
            .map(|_| {
                let [small, groups, wood, cards] = rest.numbers()?;
                let mut kind = Kind {
                    tip: rest.floats()?,
                    lacks: rest.floats::<DIRECTIONS>()?.to_vec(),
                    small: rest.rows(small)?,
                    groups: rest.rows(groups)?,
                    wood: rest.rows(wood)?,
                    cards: rest.rows(cards)?,
                    ..Kind::default()
                };
                // It has nothing in this place.
                for card in &mut kind.groups {
                    card[15] = 1.0;
                }
                Ok(kind)
            })
            .collect::<Result<Vec<_>, &'static str>>()?;
        let places = (0..places)
            .map(|_| rest.place(false))
            .collect::<Result<_, _>>()?;
        let square = |side: usize| side * side;
        let small = rest.images(4, square(small_side))?;
        let mut groups = rest.images(groups, square(group_side))?;
        let count = if has_lying { groups.len() } else { 0 };
        let lying = rest.images(count, square(group_side))?;
        let mut pictures = rest.images(branches, square(branch_side))?;
        let mut facing = rest.images(branches, square(branch_side / 2))?;
        let colors = rest.images(ROWS * SIDES, WIDTH * HEIGHT)?;
        let normals = rest.images(ROWS * SIDES, WIDTH * HEIGHT)?;
        // It has every colour times how solid it is, and as a screen shows it.
        for pixel in (groups.iter_mut().chain(&mut pictures)).flatten() {
            *pixel = for_game(undiluted(*pixel));
        }
        for pixel in facing.iter_mut().flatten() {
            *pixel = undiluted(*pixel);
        }
        only_leaning(&mut facing);
        let group_facing = lying_groups(&kinds, &lying, group_side);
        // The recipe itself is last, for people.
        rest.take(recipe)?;
        Ok(Self {
            trees: vec![BranchedTree {
                height,
                radius,
                trunk,
                model: None,
                places,
                tufts: Vec::new(),
                far: lab_pictures([&colors, &normals], [far_cover, far_light]),
            }],
            change: BranchChange {
                small: [near, far],
                sprays: [0.0; 2],
                groups: [least, most],
                crowded: ANYWHERE,
                pixels,
                fade,
                picture,
                picture_heights: 0.0,
            },
            looks: Looks {
                uneven,
                groups: [group_cover, group_light],
                branches: [branch_cover, branch_light],
                wood: wood.map(|part| part.powf(2.2)),
                withered: [1.0; 3],
                reach,
                bark: YOUNG_BARK,
                first_small: 0,
            },
            other_looks: Vec::new(),
            directions,
            small,
            small_side,
            groups,
            group_side,
            sprays: Vec::new(),
            spray_side: 8,
            branches: pictures,
            branch_side,
            facing,
            group_facing,
            spray_facing: Vec::new(),
            kinds,
            twigs: Vec::new(),
        })
    }

    /// A shader would read something else instead of what isn't there.
    fn check(&self) -> Result<(), &'static str> {
        let layer = |number: f32, count: usize| number >= 0.0 && (number as usize) < count;
        // The fourth number of a small card says which plane and which of 4 pictures.
        let small = |cards: &[[f32; 16]]| {
            (cards.iter()).all(|card| layer(card[3], self.looks.reach.len() / 2 * 4))
        };
        let pictures = |cards: &[[f32; 16]], pictures: &[Image]| {
            (cards.iter()).all(|card| layer(card[3], pictures.len()))
        };
        let kinds = self.kinds.iter().all(|kind| {
            small(&kind.small)
                && (1..=CARDS).contains(&kind.cards.len())
                && pictures(&kind.groups, &self.groups)
                && pictures(&kind.sprays, &self.sprays)
                && (kind.twigs.iter()).all(|place| place.twig < self.twigs.len())
                && (kind.cards.iter()).all(|card| layer(card[3], self.branches.len()))
        });
        let twigs = (self.twigs.iter())
            .all(|twig| small(&twig.small) && pictures(&twig.groups, &self.groups));
        let lying = [
            (&self.group_facing, &self.groups),
            (&self.spray_facing, &self.sprays),
        ];
        if (lying.iter()).any(|(lying, images)| lying.len() > images.len()) {
            return Err("there are more pictures of how things lie than of the things");
        }
        if !(1..=MOST_REACHES).contains(&self.looks.reach.len()) {
            return Err("the small cards have too many planes");
        }
        if !(1..=MOST_SHARING).contains(&self.trees.len()) {
            return Err("there are no trees, or too many");
        }
        let places = || self.trees.iter().flat_map(|tree| &tree.places);
        let has_all = |tree: &BranchedTree| {
            !tree.places.is_empty() && (!tree.trunk.is_empty() || tree.model.is_some())
        };
        // An entry in a list has 16 bits for each: see `entry` in choose_branches.wgsl.
        let twig_places: usize = self.kinds.iter().map(|kind| kind.twigs.len()).sum();
        let sizes = |tree: &BranchedTree| tree.height > 0.0 && tree.radius > 0.0;
        let in_order = |tree: &BranchedTree| {
            (tree.tufts.iter()).all(|tuft| tuft.picture < self.sprays.len())
                && tree.tufts.is_sorted_by(|a, b| a.order() <= b.order())
        };
        if !self.trees.iter().all(in_order) {
            return Err("the tufts on a tree are not in order, or have no picture");
        }
        if self.kinds.is_empty() || !self.trees.iter().all(has_all) {
            Err("a tree has no branches")
        } else if !kinds || !twigs || places().any(|place| place.kind >= self.kinds.len()) {
            Err("a part of a tree is missing")
        } else if places().count() > 0xFFFF || twig_places >= 0xFFFF {
            Err("the trees have too many branches")
        } else if !self.trees.iter().all(sizes) || self.change.pixels.min(self.change.fade) <= 0.0 {
            Err("a tree has a size of 0")
        } else {
            Ok(())
        }
    }
}

/// Older files, and the lab for whole branches, have only directions.
fn only_leaning(facing: &mut [Image]) {
    for pixel in facing.iter_mut().flatten() {
        *pixel = lying::from_direction(*pixel);
    }
}

/// How everything on the pictures of groups from the lab lies.
fn lying_groups(kinds: &[Kind], raw: &[Image], side: usize) -> Vec<Image> {
    // Some card with each picture says how large that is. They are all alike.
    let mut metres = vec![[1.0; 2]; raw.len()];
    for card in kinds.iter().flat_map(|kind| &kind.groups) {
        let long = |at: usize| card[at].hypot(card[at + 1]).hypot(card[at + 2]);
        if let Some(metres) = metres.get_mut(card[3].max(0.0) as usize) {
            *metres = [long(8), long(4)];
        }
    }
    (raw.iter().zip(metres))
        .map(|(raw, metres)| lying::from_lab(raw, side, metres))
        .collect()
}

/// Smaller versions of images are made by halving them, in blocks of 4 pixels.
fn check_sides(sides: &[usize]) -> Result<(), &'static str> {
    let works = |side: &usize| side.is_multiple_of(8) && (8..=4096).contains(side);
    if sides.iter().all(works) {
        Ok(())
    } else {
        Err("the pictures of the tree have a size that doesn't work")
    }
}

/// Both ends of every piece of a trunk.
fn pieces(rows: &[[f32; 8]]) -> Vec<[[f32; 4]; 2]> {
    (rows.iter())
        .map(|piece| [0, 4].map(|end| std::array::from_fn(|i| piece[end + i])))
        .collect()
}

impl Rest<'_> {
    fn float(&mut self) -> Result<f32, &'static str> {
        self.floats().map(|[number]| number)
    }

    fn raw_image(&mut self, [width, height]: [usize; 2]) -> Result<Image, &'static str> {
        Ok(self.take(width * height * 4)?.as_chunks().0.to_vec())
    }

    fn place(&mut self, has_brown: bool) -> Result<Place, &'static str> {
        let [kind] = self.numbers()?;
        Ok(Place {
            kind,
            at: self.floats()?,
            along: self.floats()?,
            side: self.floats()?,
            brown: if has_brown { self.floats()? } else { [0.0; 2] },
        })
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
        let mut bytes = b"BRANCH03".to_vec();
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
        // Half covered, and leaning to the side.
        bytes.extend([96, 64, 64, 128].repeat(3 * 64));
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
        let tree = BranchedTrees::read(&file()).unwrap();
        let one = &tree.trees[0];
        assert_eq!([one.height, one.radius], [5.0, 1.0]);
        assert_eq!(tree.change.groups, [2.0, 12.0]);
        assert_eq!([tree.change.pixels, tree.change.picture], [600.0, 18.0]);
        assert_eq!(one.trunk[0][1], [0.0, 5.0, 0.0, 0.01]);
        let kind = &tree.kinds[0];
        let counts = [&kind.small, &kind.groups].map(Vec::len);
        assert_eq!((counts, kind.wood.len(), kind.cards.len()), ([1, 2], 1, 3));
        assert_eq!(one.places[1].at, [0.0, 2.0, 0.0, 1.0]);
        assert_eq!(one.places[1].side[3], 0.9);
        assert_eq!([tree.groups.len(), tree.facing.len()], [3, 2]);
        assert_eq!(tree.group_facing.len(), 3);
        let ([along, _, side], sky) = lying::direction(tree.group_facing[0][5]);
        assert!(along.abs() < 0.03 && (side - 1.0).abs() < 0.03, "{side}");
        assert!((sky - 1.0).abs() < 0.03);
    }

    #[test]
    fn pictures_stand_upright_and_have_their_full_colour() {
        let tree = BranchedTrees::read(&file()).unwrap();
        let pictures = &tree.trees[0].far;
        let last = ALL_SIDES * (HEIGHT - 1);
        assert_eq!(pictures.colors[0][0][3], 0);
        // Half covered, so twice the colour that is in the file.
        assert_eq!(pictures.normals[2][last][..3], [99, 199, 49]);
        assert_eq!(for_game([99, 199, 49, 0])[1], 194);
        // A quarter of the light is half of its root.
        assert_eq!(pictures.colors[2][last][1], 97);
        assert!(pictures.colors[2][last][3] >= 128);
    }

    /// What is left of a tree after writing and reading it. Everything has to be the same,
    /// but pictures may differ a little.
    fn after_a_file(tree: &BranchedTrees) -> BranchedTrees {
        fn pictures(tree: &mut BranchedTrees) -> Vec<&mut Image> {
            let shared = (tree.small.iter_mut())
                .chain(&mut tree.groups)
                .chain(&mut tree.sprays)
                .chain(&mut tree.branches)
                .chain(&mut tree.facing)
                .chain(&mut tree.group_facing)
                .chain(&mut tree.spray_facing);
            let far = (tree.trees.iter_mut())
                .flat_map(|tree| tree.far.colors.iter_mut().chain(&mut tree.far.normals));
            shared.chain(far).collect()
        }
        let mut read = BranchedTrees::read(&tree.write()).unwrap();
        let mut wanted = tree.clone();
        let (new, old) = (pictures(&mut read), pictures(&mut wanted));
        assert_eq!(new.len(), old.len());
        for (new, old) in new.into_iter().zip(old) {
            assert_eq!(new.len(), old.len());
            for (new, old) in new.as_flattened().iter().zip(old.as_flattened()) {
                assert!(new.abs_diff(*old) <= 5, "{new} instead of {old}");
            }
            *old = new.clone();
        }
        assert_eq!(read, wanted);
        read
    }

    #[test]
    fn two_species_together_keep_their_own_parts() {
        let picture = |red: u8| vec![[red, 0, 0, 255]; 64];
        let species = |twig: u8, tufts: &[u8]| {
            let mut one = BranchedTrees::read(&file()).unwrap();
            one.sprays = [&[twig], tufts].concat().into_iter().map(picture).collect();
            one.spray_facing = vec![vec![[twig; 4]; 16]];
            one.kinds[0].sprays = vec![[0.0; 16]];
            one.kinds[0].twigs = vec![TwigPlace {
                twig: 0,
                at: [0.5; 4],
                along: [1.0, 0.0, 0.0, 1.0],
                side: [0.0, 0.0, 1.0, 0.01],
            }];
            one.twigs = vec![Twig {
                groups: vec![[1.0; 16]],
                ..Twig::default()
            }];
            let tufts = (1..=tufts.len()).map(|picture| Tuft {
                picture,
                ..Tuft::default()
            });
            one.trees[0].tufts = tufts.collect();
            one.looks.uneven = f32::from(twig);
            one
        };
        let [firs, hemlocks] = [species(1, &[50, 60]), species(2, &[60, 70])];
        let both = firs.clone().with(hemlocks.clone()).unwrap();
        let reds: Vec<u8> = both.sprays.iter().map(|picture| picture[0][0]).collect();
        // Twigs first, and what both have only once.
        assert_eq!(reds, [1, 2, 50, 60, 70]);
        assert_eq!(both.spray_facing.len(), 2);
        // Every part still leads to the same pictures as before.
        for (number, one) in [&firs, &hemlocks].into_iter().enumerate() {
            let kind = &both.kinds[both.trees[number].places[1].kind];
            assert_eq!((kind.species, kind.twigs[0].twig), (number, number));
            let old = &one.kinds[0];
            let same = |new: f32, all: &[Image], old: f32, own: &[Image]| {
                assert_eq!(all[new as usize], own[old as usize]);
            };
            same(
                kind.sprays[0][3],
                &both.sprays,
                old.sprays[0][3],
                &one.sprays,
            );
            same(
                kind.groups[0][3],
                &both.groups,
                old.groups[0][3],
                &one.groups,
            );
            same(
                kind.cards[0][3],
                &both.branches,
                old.cards[0][3],
                &one.branches,
            );
            assert_eq!(kind.cards[0][3] as usize, number * one.branches.len() + 1);
            assert_eq!(kind.small, old.small);
            let twig = &both.twigs[number].groups[0];
            assert_eq!(twig[3] as usize, number * one.groups.len() + 1);
            let tufts = both.trees[number].tufts.iter().zip(&one.trees[0].tufts);
            for (new, old) in tufts {
                assert_eq!(both.sprays[new.picture], one.sprays[old.picture]);
            }
        }
        assert_eq!(both.other_looks[0].uneven, 2.0);
        assert_eq!(both.other_looks[0].first_small, firs.small.len());
        assert_eq!(both.small.len(), 8);
        // Not without room for all pictures, or with those of another size.
        let mut many = hemlocks.clone();
        many.branches = vec![many.branches[0].clone(); MOST_LAYERS];
        many.facing = vec![many.facing[0].clone(); MOST_LAYERS];
        assert!(firs.clone().with(many).is_err());
        let mut large = hemlocks;
        large.branch_side *= 2;
        assert!(firs.with(large).is_err());
    }

    #[test]
    fn a_tree_from_the_baker_survives_being_written_and_read() {
        let mut tree = BranchedTrees::read(&file()).unwrap();
        assert_eq!(tree.kinds[0].groups[1][15], 1.0);
        for model in [None, Some(TreeMesh::default())] {
            tree.trees[0].model = model;
            let bytes = tree.write();
            after_a_file(&tree);
            assert!(BranchedTrees::read(&bytes[..bytes.len() - 1]).is_err());
        }
        tree.sprays = vec![vec![[1, 2, 3, 4]; 64]];
        tree.spray_facing = vec![vec![[7, 80, 200, 255]; 16]];
        tree.kinds[0].sprays = vec![[0.0; 16]];
        tree.change.sprays = [1.0, 2.0];
        tree.change.picture_heights = 3.6;
        // Another tree with the same branches, and a twig of theirs.
        tree.trees.push(tree.trees[0].clone());
        tree.trees[1].places[1].brown = [0.5, 0.1];
        tree.twigs = vec![Twig {
            groups: vec![[1.0; 16]],
            wood: vec![[0.1; 8]],
            ..Twig::default()
        }];
        tree.kinds[0].twigs = vec![TwigPlace {
            twig: 0,
            at: [0.5; 4],
            along: [1.0, 0.0, 0.0, 1.0],
            side: [0.0, 0.0, 1.0, 0.01],
        }];
        tree.trees[1].tufts = [0.2, 0.7]
            .map(|from| Tuft {
                at: [1.0, 2.0, 3.0],
                along: [0.0, -0.3, 0.0],
                from,
                across: [0.1, 0.0, 0.0],
                moment: 0.4,
                bright: 0.9,
                is_wrapped: from > 0.5,
                ..Tuft::default()
            })
            .to_vec();
        after_a_file(&tree);
        let mut broken = tree.clone();
        broken.trees[1].tufts.swap(0, 1);
        assert!(BranchedTrees::read(&broken.write()).is_err());
        broken.trees[1].tufts.swap(0, 1);
        broken.trees[1].tufts[1].picture = 1;
        assert!(BranchedTrees::read(&broken.write()).is_err());
        // There is no second picture, and no second twig.
        let mut broken = tree.clone();
        broken.kinds[0].sprays[0][3] = 1.0;
        assert!(BranchedTrees::read(&broken.write()).is_err());
        tree.kinds[0].twigs[0].twig = 1;
        assert!(BranchedTrees::read(&tree.write()).is_err());
    }

    #[test]
    fn one_tree_of_many_keeps_only_its_own_branches() {
        let mut trees = BranchedTrees::read(&file()).unwrap();
        // Another kind with other pictures, which only the second tree has.
        let (mut kind, mut tree) = (trees.kinds[0].clone(), trees.trees[0].clone());
        kind.tip[3] = 7.0;
        for card in &mut kind.cards {
            card[3] = 2.0;
        }
        trees.branches.push(vec![[9; 4]; 16 * 16]);
        trees.facing.push(vec![[8; 4]; 8 * 8]);
        trees.kinds.push(kind);
        tree.places[0].kind = 1;
        tree.places[1].kind = 1;
        trees.trees.push(tree);
        assert_eq!(trees.check(), Ok(()));
        let one = trees.only(1);
        assert_eq!(one.check(), Ok(()));
        assert_eq!((one.trees.len(), one.kinds.len()), (1, 1));
        assert_eq!(one.kinds[0].tip[3], 7.0);
        let picture = one.kinds[0].cards[0][3] as usize;
        assert_eq!(one.branches[picture][0], [9; 4]);
        assert_eq!(one.facing[picture][0], [8; 4]);
        // Its cards still share that.
        assert!((one.kinds[0].cards.iter()).all(|card| card[3] as usize == picture));
        assert_eq!(one.branches.len(), 1);
    }

    #[test]
    fn broken_trees_are_refused() {
        let file = file();
        assert!(BranchedTrees::read(b"TWIGS 01").is_err());
        for length in [20, 100, 1000, file.len() - 1] {
            assert!(BranchedTrees::read(&file[..length]).is_err(), "{length}");
        }
        let mut tree = BranchedTrees::read(&file).unwrap();
        tree.trees[0].places[0].kind = 1;
        assert!(tree.check().is_err());
        tree.trees[0].places[0].kind = 0;
        tree.kinds[0].groups[0][3] = 3.0;
        assert!(tree.check().is_err());
    }
}
