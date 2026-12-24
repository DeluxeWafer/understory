//! Turns source data into the files the game uses: the shape of the land, see
//! `terrain.rs`, and its rock, see `geology.rs`. Later also Blender models.

mod geology;
mod terrain;

use std::{error::Error, fs};

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let (output, baked) = match arguments[..] {
        ["terrain", input, output, metres] => {
            (output, terrain::bake(&fs::read(input)?, metres.parse()?)?)
        }
        ["geology", input, heights, output] => {
            let (outlines, heights) = (fs::read_to_string(input)?, fs::read(heights)?);
            (output, geology::bake(&outlines, &heights)?)
        }
        _ => {
            return Err(
                "usage: baker terrain <input> <output> <metres per unit of height>\n\
                 or: baker geology <input> <baked heights> <output>"
                    .into(),
            );
        }
    };
    fs::write(output, &baked)?;
    println!("{} bytes", baked.len());
    Ok(())
}
