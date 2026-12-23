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
        ["geology", input, output] => (output, geology::bake(&fs::read_to_string(input)?)?),
        _ => {
            return Err(
                "usage: baker terrain <input> <output> <metres per unit of height>\n\
                 or: baker geology <input> <output>"
                    .into(),
            );
        }
    };
    fs::write(output, &baked)?;
    println!("{} bytes", baked.len());
    Ok(())
}
