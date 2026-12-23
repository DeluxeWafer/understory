//! Turns source data into the files the game uses. So far, only terrain: see
//! `terrain.rs`. Later also Blender models.

mod terrain;

use std::{error::Error, fs};

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [kind, input, output] = arguments.as_slice() else {
        return Err("usage: baker terrain <input> <output>".into());
    };
    if kind != "terrain" {
        return Err(format!("can't bake {kind}").into());
    }
    let baked = terrain::bake(&fs::read(input)?)?;
    fs::write(output, &baked)?;
    println!("{} bytes", baked.len());
    Ok(())
}
