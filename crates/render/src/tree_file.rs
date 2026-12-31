//! The file with a finished tree species. `tools/baker` writes it, and the game
//! reads it.

use crate::{
    compress::Blocks,
    materials::{ALMOST_NONE, BARK_STEPS, GROUND, GROWN_BARK, Materials},
    mesh::{LONGEST_BRANCH, REPEATS, TreeMesh, TreeVertex, VERTEX_BYTES, vertex_bytes},
};

/// The shapes of one species, and what they are made of.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Species {
    pub shapes: Vec<TreeShape>,
    /// See [`Materials`].
    pub images: Vec<Vec<[u8; 4]>>,
    pub image_side: usize,
    pub barks: Vec<Vec<[u8; 4]>>,
    pub bark_size: [usize; 2],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TreeShape {
    /// With every twig, and simpler.
    pub meshes: [TreeMesh; 2],
    /// Metres.
    pub height: f32,
    /// Of the widest part, from the trunk.
    pub radius: f32,
}

/// Two bytes for each number are enough for meshes with this many corners.
const SHORT_INDICES: usize = 1 << 16;

/// The first bytes, with a version at the end.
const START: &[u8; 8] = b"TREES 04";
/// The same, but the barks are large pictures of leaves, with holes.
const START_LEAVES: &[u8; 8] = b"TREES 05";

impl Species {
    pub fn materials(&self) -> Materials<'_> {
        Materials {
            images: &self.images,
            side: self.image_side,
            barks: &self.barks,
            bark_size: self.bark_size,
            small_cards: 0,
            bumpy: 0,
        }
    }

    /// Whole numbers and sizes first, then the images, then every mesh.
    /// Images lose a little by being compressed.
    pub fn write(&self) -> Vec<u8> {
        let has_leaves = self.materials().has_large_leaves();
        let mut bytes = if has_leaves { START_LEAVES } else { START }.to_vec();
        let [wide, tall] = self.bark_size;
        let counts = [self.shapes.len(), self.images.len(), self.barks.len()];
        for number in counts.into_iter().chain([self.image_side, wide, tall]) {
            bytes.extend((number as u32).to_le_bytes());
        }
        for image in &self.images {
            // Bark has no holes, and then half the size is enough.
            let cut_out = image.iter().any(|pixel| pixel[3] < 255);
            bytes.push(u8::from(cut_out));
            bytes.extend(blocks(cut_out).compress(image, self.image_side));
        }
        for bark in &self.barks {
            bytes.extend(blocks(has_leaves).compress(bark, wide));
        }
        for shape in &self.shapes {
            bytes.extend(shape.height.to_le_bytes());
            bytes.extend(shape.radius.to_le_bytes());
            for mesh in &shape.meshes {
                bytes.extend(mesh_bytes(mesh));
            }
        }
        bytes
    }

    pub fn read(bytes: &[u8]) -> Result<Self, &'static str> {
        let mut rest = Rest(bytes);
        let start = rest.take(START.len())?;
        let has_leaves = start == START_LEAVES;
        if !has_leaves && start != START {
            return Err("not a tree file of this version");
        }
        let [shapes, images, barks] = [rest.number()?, rest.number()?, rest.number()?];
        let [side, wide, tall] = [rest.number()?, rest.number()?, rest.number()?];
        // So that nothing below gets too large.
        if side.max(wide).max(tall) > 1 << 14 {
            return Err("the images are too large");
        }
        let mut species = Self {
            image_side: side,
            bark_size: [wide, tall],
            ..Self::default()
        };
        for _ in 0..images {
            let [cut_out] = rest.array()?;
            let blocks = blocks(cut_out > 0);
            let image = rest.take(side.div_ceil(4).pow(2) * blocks.bytes())?;
            species.images.push(blocks.restore(image, [side; 2]));
        }
        for _ in 0..barks {
            let count = wide.div_ceil(4) * tall.div_ceil(4);
            let blocks = blocks(has_leaves);
            let image = rest.take(count * blocks.bytes())?;
            species.barks.push(blocks.restore(image, [wide, tall]));
        }
        for _ in 0..shapes {
            species.shapes.push(TreeShape {
                height: f32::from_le_bytes(rest.array()?),
                radius: f32::from_le_bytes(rest.array()?),
                meshes: [
                    rest.mesh_of([images, barks], has_leaves)?,
                    rest.mesh_of([images, barks], has_leaves)?,
                ],
            });
        }
        if rest.0.is_empty() {
            Ok(species)
        } else {
            Err("the file is too long")
        }
    }
}

/// How many corners and triangles there are, and then all of them. [`Rest::mesh`] reads
/// it.
pub(crate) fn mesh_bytes(mesh: &TreeMesh) -> Vec<u8> {
    let mut bytes = Vec::new();
    for number in [mesh.vertices.len(), mesh.indices.len()] {
        bytes.extend((number as u32).to_le_bytes());
    }
    bytes.extend(mesh.vertices.iter().flat_map(vertex_bytes));
    if mesh.vertices.len() <= SHORT_INDICES {
        let indices = mesh.indices.iter().map(|index| *index as u16);
        bytes.extend(indices.flat_map(u16::to_le_bytes));
    } else {
        let indices = mesh.indices.iter().copied();
        bytes.extend(indices.flat_map(u32::to_le_bytes));
    }
    bytes
}

/// An image as [`Rest::image`] reads it: compressed, and blocks that follow the same one, such
/// as those of an empty background, are only counted.
pub(crate) fn image_bytes(image: &[[u8; 4]], width: usize) -> Vec<u8> {
    let cut_out = image.iter().any(|pixel| pixel[3] < 255);
    let blocks = blocks(cut_out);
    let all = blocks.compress(image, width);
    let all: Vec<&[u8]> = all.chunks_exact(blocks.bytes()).collect();
    let mut bytes = vec![u8::from(cut_out)];
    let mut before = NO_BLOCK.as_slice();
    let mut rest = all.as_slice();
    while !rest.is_empty() {
        let is_same = |block: &&&[u8]| **block == &before[..blocks.bytes()];
        let same = rest.iter().take(MOST_BLOCKS).take_while(is_same).count();
        rest = &rest[same..];
        let mut new = 0;
        while new < rest.len().min(MOST_BLOCKS) && rest[new] != &before[..blocks.bytes()] {
            before = rest[new];
            new += 1;
        }
        for count in [same, new] {
            bytes.extend((count as u16).to_le_bytes());
        }
        bytes.extend(rest[..new].concat());
        rest = &rest[new..];
    }
    bytes
}

/// What the first block of an image is compared with.
const NO_BLOCK: [u8; 16] = [0; 16];
/// Their count has two bytes.
const MOST_BLOCKS: usize = u16::MAX as usize;

fn blocks(cut_out: bool) -> Blocks {
    if cut_out { Blocks::Bc3 } else { Blocks::Bc1 }
}

/// What hasn't been read yet.
pub(crate) struct Rest<'a>(pub &'a [u8]);

impl<'a> Rest<'a> {
    pub fn take(&mut self, count: usize) -> Result<&'a [u8], &'static str> {
        let (taken, rest) = self
            .0
            .split_at_checked(count)
            .ok_or("the file is cut off")?;
        self.0 = rest;
        Ok(taken)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], &'static str> {
        let taken = self.take(N)?;
        Ok(std::array::from_fn(|index| taken[index]))
    }

    fn number(&mut self) -> Result<usize, &'static str> {
        Ok(u32::from_le_bytes(self.array()?) as usize)
    }

    pub fn numbers<const N: usize>(&mut self) -> Result<[usize; N], &'static str> {
        let words = self.take(N * 4)?.as_chunks().0;
        Ok(std::array::from_fn(|i| {
            u32::from_le_bytes(words[i]) as usize
        }))
    }

    pub fn floats<const N: usize>(&mut self) -> Result<[f32; N], &'static str> {
        let words = self.take(N * 4)?.as_chunks().0;
        let floats = std::array::from_fn(|i| f32::from_le_bytes(words[i]));
        if floats.iter().all(|float| float.is_finite()) {
            Ok(floats)
        } else {
            Err("a number in the file is broken")
        }
    }

    pub fn rows<const N: usize>(&mut self, count: usize) -> Result<Vec<[f32; N]>, &'static str> {
        (0..count).map(|_| self.floats()).collect()
    }

    /// Not compressed.
    pub fn images(
        &mut self,
        count: usize,
        pixels: usize,
    ) -> Result<Vec<Vec<[u8; 4]>>, &'static str> {
        let image = |_| Ok(self.take(pixels * 4)?.as_chunks().0.to_vec());
        (0..count).map(image).collect()
    }

    /// Written by [`image_bytes`].
    pub fn image(&mut self, [width, height]: [usize; 2]) -> Result<Vec<[u8; 4]>, &'static str> {
        let [cut_out] = self.array()?;
        let blocks = blocks(cut_out > 0);
        let count = width.div_ceil(4) * height.div_ceil(4);
        let mut all: Vec<u8> = Vec::with_capacity(count * blocks.bytes());
        while all.len() < count * blocks.bytes() {
            let [same, new] = [self.array()?, self.array()?].map(u16::from_le_bytes);
            let [same, new] = [same, new].map(usize::from);
            let left = count - all.len() / blocks.bytes();
            if same + new == 0 || same + new > left {
                return Err("a picture has a wrong size");
            }
            let mut before = [0; 16];
            let before = &mut before[..blocks.bytes()];
            if let Some(last) = all.rchunks_exact(blocks.bytes()).next() {
                before.copy_from_slice(last);
            }
            for _ in 0..same {
                all.extend_from_slice(before);
            }
            all.extend_from_slice(self.take(new * blocks.bytes())?);
        }
        Ok(blocks.restore(&all, [width, height]))
    }

    /// A mesh whose materials are in another file.
    pub fn mesh(&mut self) -> Result<TreeMesh, &'static str> {
        self.mesh_of([usize::from(GROWN_BARK); 2], false)
    }

    /// `images` and `barks` are how many there are. `has_leaves` is whether the barks are
    /// leaves, each with its normal map.
    fn mesh_of(
        &mut self,
        [images, barks]: [usize; 2],
        has_leaves: bool,
    ) -> Result<TreeMesh, &'static str> {
        let [vertices, indices] = [self.number()?, self.number()?];
        let too_large = "a mesh is too large";
        let bytes = self.take(vertices.checked_mul(VERTEX_BYTES).ok_or(too_large)?)?;
        let vertices: Vec<_> = (bytes.as_chunks().0.iter()).map(vertex_from).collect();
        let indices: Vec<_> = if vertices.len() <= SHORT_INDICES {
            let bytes = self.take(indices.checked_mul(2).ok_or(too_large)?)?;
            let numbers = bytes.as_chunks().0.iter();
            numbers
                .map(|index| u32::from(u16::from_le_bytes(*index)))
                .collect()
        } else {
            let bytes = self.take(indices.checked_mul(4).ok_or(too_large)?)?;
            let numbers = bytes.as_chunks().0.iter();
            numbers.map(|index| u32::from_le_bytes(*index)).collect()
        };
        let is_there = |vertex: &TreeVertex| match vertex.material.checked_sub(GROWN_BARK) {
            Some(leaf) if has_leaves => usize::from(leaf) + 1 < barks,
            // It can be between two. Files round a little.
            Some(first) => {
                let last = (vertex.moment * BARK_STEPS - ALMOST_NONE).ceil() as usize;
                usize::from(first) + last < barks
            }
            None => vertex.material == GROUND || usize::from(vertex.material) < images,
        };
        if indices
            .iter()
            .any(|index| *index as usize >= vertices.len())
            || vertices.iter().any(|vertex| !is_there(vertex))
        {
            return Err("a mesh points to something that isn't there");
        }
        Ok(TreeMesh { vertices, indices })
    }
}

/// Undoes [`vertex_bytes`].
fn vertex_from(bytes: &[u8; VERTEX_BYTES]) -> TreeVertex {
    let float = |at: usize| f32::from_le_bytes(std::array::from_fn(|i| bytes[at + i]));
    let part = |at: usize| f32::from(i8::from_le_bytes([bytes[at]])) / 127.0;
    let share = |at: usize| f32::from(u16::from_le_bytes([bytes[at], bytes[at + 1]])) / 65535.0;
    TreeVertex {
        position: [float(0), float(4), float(8)],
        normal: [part(12), part(13), part(14)],
        open_sky: part(15),
        color: [bytes[16], bytes[17], bytes[18]],
        material: bytes[19],
        uv: [share(20) * REPEATS, share(22) * REPEATS],
        along_branch: share(24) * LONGEST_BRANCH,
        moment: share(26),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn species() -> Species {
        let vertex = |x| TreeVertex {
            position: [x, 2.5, -1.0],
            normal: [0.0, 1.0, 0.0],
            open_sky: 1.0,
            color: [1, 2, 3],
            material: if x > 1.0 { GROWN_BARK } else { 1 },
            uv: [0.0, REPEATS],
            along_branch: LONGEST_BRANCH,
            moment: if x > 1.0 { 0.0 } else { 1.0 },
        };
        let mesh = TreeMesh {
            vertices: vec![vertex(0.0), vertex(1.0), vertex(2.0)],
            indices: vec![0, 2, 1],
        };
        Species {
            shapes: vec![TreeShape {
                meshes: [mesh.clone(), mesh],
                height: 30.0,
                radius: 4.0,
            }],
            images: vec![vec![[255, 0, 255, 255]; 4], vec![[0, 255, 0, 9]; 4]],
            image_side: 2,
            barks: vec![vec![[255, 0, 0, 255]; 8]],
            bark_size: [2, 4],
        }
    }

    #[test]
    fn a_mesh_with_bark_that_is_missing_is_refused() {
        let mut species = species();
        species.barks.clear();
        assert!(Species::read(&species.write()).is_err());
    }

    #[test]
    fn a_species_survives_being_written_and_read() {
        assert_eq!(Species::read(&species().write()), Ok(species()));
    }

    /// Large leaves have holes, and each needs its normal map.
    #[test]
    fn large_leaves_survive_with_their_holes() {
        let mut species = species();
        species.barks = vec![vec![[0, 255, 0, 0]; 8], vec![[0, 255, 0, 85]; 8]];
        let bytes = species.write();
        assert_eq!(Species::read(&bytes).as_ref(), Ok(&species));
        species.barks.pop();
        assert!(Species::read(&species.write()).is_err());
    }

    #[test]
    fn repeated_blocks_are_only_counted() {
        let size = [64, 32];
        let shade = |index: usize| [8 * (index / 4 % 16) as u8, 0, 0, 255];
        let mut image = vec![[0; 4]; 64 * 32];
        let read = |bytes: &[u8]| Rest(bytes).image(size);
        // Whether it is empty, one line of something, or never the same.
        let empty = image_bytes(&image, 64);
        assert_eq!(empty.len(), 1 + 4);
        assert_eq!(read(&empty).as_ref(), Ok(&image));
        for (index, pixel) in image[640..896].iter_mut().enumerate() {
            *pixel = shade(index);
        }
        let line = image_bytes(&image, 64);
        assert!(line.len() < 64 * 32 / 2, "{}", line.len());
        assert_eq!(
            read(&line).unwrap(),
            Blocks::Bc3.restore(&Blocks::Bc3.compress(&image, 64), size)
        );
        let full: Vec<_> = (0..64 * 32).map(shade).collect();
        let bytes = image_bytes(&full, 64);
        assert_eq!(bytes[0], 0);
        assert_eq!(
            read(&bytes).unwrap(),
            Blocks::Bc1.restore(&Blocks::Bc1.compress(&full, 64), size)
        );
        for length in 0..line.len() {
            assert!(read(&line[..length]).is_err(), "{length}");
        }
        // More blocks than there are, and none at all.
        assert!(Rest(&empty).image([32, 32]).is_err());
        assert!(read(&[1, 0, 0, 0, 0]).is_err());
    }

    #[test]
    fn more_equal_blocks_than_can_be_counted_at_once() {
        let mut image = vec![[0; 4]; 1024 * 1200];
        image[1024 * 1199] = [255; 4];
        let bytes = image_bytes(&image, 1024);
        assert!(bytes.len() < 100);
        assert_eq!(Rest(&bytes).image([1024, 1200]), Ok(image));
    }

    #[test]
    fn large_meshes_survive_too() {
        let mut species = species();
        // More corners than two bytes can count.
        let mesh = &mut species.shapes[0].meshes[0];
        mesh.vertices.resize(70_000, mesh.vertices[1]);
        mesh.indices.push(69_999);
        assert_eq!(Species::read(&species.write()), Ok(species));
    }

    #[test]
    fn damaged_files_are_refused() {
        let bytes = species().write();
        for length in [0, 7, 30, bytes.len() - 1] {
            assert!(Species::read(&bytes[..length]).is_err(), "{length}");
        }
        assert!(Species::read(&[&bytes[..], &[0]].concat()).is_err());
        // The last corner's number.
        let mut wrong = bytes.clone();
        let last = bytes.len() - 2;
        wrong[last] = 3;
        assert!(Species::read(&wrong).is_err());
    }
}
