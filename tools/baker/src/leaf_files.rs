//! Pictures of bark and leaves as files, to be changed in an image editor.
//!
//! They are TGA files, because those are simple enough to read and write without
//! a library, and because they keep the transparent parts. GIMP, Krita and
//! Photoshop can all open them.

use std::{fs, io, path::Path};

use crate::{
    species::Kind,
    tree_images::{Image, SIDE, all, rough},
};

/// Pictures in here are used instead of those the baker draws itself.
pub const FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/tree_images");

/// In the order of `Material` in trees.rs. The last two are only for conifers.
const NAMES: [&str; 8] = [
    "old_bark",
    "young_bark",
    "twig",
    "other_twig",
    "branch",
    "dead_twig",
    "rough_twig",
    "rough_branch",
];

/// All pictures of a species, as the baker draws them.
pub fn drawn(kind: &Kind) -> Vec<Image> {
    let mut images = all(&kind.look);
    if kind.volume.limbs {
        images.extend(rough(&kind.look));
    }
    images
}

/// The same, but with those that are in `folder`.
pub fn images(kind: &Kind, folder: &str) -> Result<Vec<Image>, String> {
    let mut images = drawn(kind);
    for (image, name) in images.iter_mut().zip(NAMES) {
        let file = format!("{folder}/{}/{name}.tga", kind.name);
        match fs::read(&file) {
            Ok(bytes) => {
                *image = read(&bytes).map_err(|error| format!("{file}: {error}"))?;
                println!("using {}/{name}.tga", kind.name);
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("{file}: {error}")),
        }
    }
    Ok(images)
}

/// Writes the pictures that the baker draws, one folder for every species.
pub fn export(kind: &Kind, folder: &str) -> io::Result<()> {
    let folder = Path::new(folder).join(kind.name);
    fs::create_dir_all(&folder)?;
    for (image, name) in drawn(kind).iter().zip(NAMES) {
        fs::write(
            folder.join(name).with_extension("tga"),
            write(image, [SIDE; 2]),
        )?;
    }
    Ok(())
}

/// How many bytes come before the pixels.
const HEADER: usize = 18;
/// In the header: the first row is the top one.
const TOP_FIRST: u8 = 0x20;

/// `size` is its width and height.
pub fn write(image: &[[u8; 4]], size: [usize; 2]) -> Vec<u8> {
    let mut bytes = vec![0; HEADER];
    // Colours, not compressed.
    bytes[2] = 2;
    for (at, side) in [12, 14].into_iter().zip(size) {
        bytes[at..at + 2].copy_from_slice(&(side as u16).to_le_bytes());
    }
    // 32 bits for a pixel, and 8 of those say how solid it is.
    bytes[16] = 32;
    bytes[17] = TOP_FIRST | 8;
    bytes.extend(image.iter().flat_map(|[r, g, b, a]| [*b, *g, *r, *a]));
    bytes
}

fn read(bytes: &[u8]) -> Result<Image, String> {
    let header = bytes.get(..HEADER).ok_or("not a TGA file")?;
    let number = |at: usize| usize::from(u16::from_le_bytes([header[at], header[at + 1]]));
    let size = [number(12), number(14)];
    if size != [SIDE; 2] {
        return Err(format!(
            "it is {} x {} pixels, but has to be {SIDE} x {SIDE}",
            size[0], size[1]
        ));
    }
    let depth = usize::from(header[16]) / 8;
    // Compressed or not. Without a list of colours.
    let is_packed = match (header[1], header[2]) {
        (0, 2) => false,
        (0, 10) => true,
        _ => return Err("save it as a TGA file with RGB colours".to_owned()),
    };
    if depth != 3 && depth != 4 {
        return Err("save it with 24 or 32 bits for each pixel".to_owned());
    }
    let cut_off = "the file is cut off";
    let mut rest = bytes
        .get(HEADER + usize::from(header[0])..)
        .ok_or(cut_off)?;
    let mut take = |count: usize| {
        let (taken, after) = rest.split_at_checked(count).ok_or(cut_off)?;
        rest = after;
        Ok::<_, String>(taken)
    };
    let color = |pixel: &[u8]| {
        let solid = pixel.get(3).copied().unwrap_or(255);
        [pixel[2], pixel[1], pixel[0], solid]
    };
    let mut image: Image = Vec::with_capacity(SIDE * SIDE);
    while image.len() < SIDE * SIDE {
        if !is_packed {
            image.push(color(take(depth)?));
            continue;
        }
        // Either one pixel many times, or many different ones.
        let start = take(1)?[0];
        let count = usize::from(start & 127) + 1;
        if start > 127 {
            let pixel = color(take(depth)?);
            image.extend(std::iter::repeat_n(pixel, count));
        } else {
            image.extend(take(depth * count)?.chunks(depth).map(color));
        }
    }
    image.truncate(SIDE * SIDE);
    if header[17] & TOP_FIRST == 0 {
        let rows: Vec<_> = image.chunks(SIDE).rev().map(<[_]>::to_vec).collect();
        image = rows.concat();
    }
    fill_holes(&mut image);
    Ok(image)
}

/// Many programs make transparent pixels black or white. That colour would show
/// around the leaves from afar, so those get the average of the others.
fn fill_holes(image: &mut Image) {
    let mut sum = [0u64; 3];
    let mut count = 0;
    for pixel in image.iter().filter(|pixel| pixel[3] >= 128) {
        count += 1;
        for (sum, part) in sum.iter_mut().zip(pixel) {
            *sum += u64::from(*part);
        }
    }
    if count == 0 {
        return;
    }
    let [r, g, b] = sum.map(|sum| (sum / count) as u8);
    for pixel in image.iter_mut().filter(|pixel| pixel[3] == 0) {
        *pixel = [r, g, b, 0];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::species::KINDS;

    #[test]
    fn pictures_survive_being_a_file() {
        let image = &drawn(&KINDS[0])[2];
        let solid = |image: &Image| -> Vec<_> {
            image.iter().filter(|pixel| pixel[3] > 0).copied().collect()
        };
        let back = read(&write(image, [SIDE; 2])).unwrap();
        assert_eq!(solid(image), solid(&back));
        assert!(back.iter().zip(image).all(|(new, old)| new[3] == old[3]));
        assert!(read(&write(image, [SIDE; 2])[..1000]).is_err());
        assert!(read(b"not a picture").is_err());

        // Compressed and with the last row first, as image editors save them.
        let mut packed = write(image, [SIDE; 2])[..HEADER].to_vec();
        packed[2] = 10;
        packed[17] = 8;
        for row in image.chunks(SIDE).rev() {
            for part in row.chunks(128) {
                packed.push(part.len() as u8 - 1);
                packed.extend(part.iter().flat_map(|[r, g, b, a]| [*b, *g, *r, *a]));
            }
        }
        assert_eq!(read(&packed).unwrap(), back);
        let mut same = packed[..HEADER].to_vec();
        for _ in 0..SIDE * SIDE / 128 {
            same.extend([255, 1, 2, 3, 200]);
        }
        assert_eq!(read(&same).unwrap(), vec![[3, 2, 1, 200]; SIDE * SIDE]);
    }

    #[test]
    fn a_changed_picture_replaces_the_drawn_one() {
        let folder = std::env::temp_dir().join(format!("tree_images_{}", std::process::id()));
        let kind = &KINDS[0];
        fs::create_dir_all(folder.join(kind.name)).unwrap();
        let changed = vec![[200, 30, 30, 255]; SIDE * SIDE];
        let file = folder.join(kind.name).join("twig.tga");
        fs::write(&file, write(&changed, [SIDE; 2])).unwrap();
        let images = images(kind, folder.to_str().unwrap());
        fs::remove_dir_all(&folder).unwrap();
        let (images, drawn) = (images.unwrap(), drawn(kind));
        assert_eq!(images[2], changed);
        assert_eq!(images[3..], drawn[3..]);
        assert_eq!(images.len(), NAMES.len());
    }
}
