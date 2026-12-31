//! Turns source data into the files the game uses: the shape of the land, see
//! `terrain.rs`, its rock, see `geology.rs`, and its trees, see `species.rs` and `trees.rs`.

mod bark;
mod devils_club;
mod epiphytes;
mod evolve;
mod ferns;
mod floor;
mod floor_images;
mod geology;
mod grape;
mod ground_lab;
mod ground_plants;
mod growth;
mod huckleberry;
mod leaf_files;
mod leaves;
mod rhododendron;
mod shared_branches;
mod shrubs;
mod soil;
mod species;
mod sprays;
mod terrain;
mod tree_images;
mod trees;
mod veins;
mod vine_maple;

use std::{error::Error, fs};

use evolve::{Land, NewGround};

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
        ["slides", outlines, geology, output] => {
            let (outlines, geology) = (fs::read_to_string(outlines)?, fs::read(geology)?);
            (output, geology::bake_slides(&outlines, &geology)?)
        }
        ["evolve", heights, geology, new_heights, new_geology] => {
            let (heights, geology) = (fs::read(heights)?, fs::read(geology)?);
            let (heights, geology) = evolve(&heights, &geology)?;
            fs::write(new_heights, heights)?;
            (new_geology, geology)
        }
        ["trees", folder] => {
            // At the same time, because every species takes a while.
            return std::thread::scope(|scope| {
                let tasks = species::KINDS.each_ref().map(|kind| {
                    scope.spawn(move || {
                        let file = format!("{folder}/{}.trees", kind.name);
                        if kind.trees.is_empty() {
                            let baked = vine_maple::bake(&kind.look).write();
                            println!("{file}: {} bytes", baked.len());
                            return fs::write(file, baked);
                        }
                        let images = leaf_files::images(kind, leaf_files::FOLDER);
                        let images = images.map_err(std::io::Error::other)?;
                        let baked = trees::bake(kind, images, bark::for_game(kind.barks)).write();
                        println!("{file}: {} bytes", baked.len());
                        fs::write(file, baked)
                    })
                });
                for task in tasks {
                    task.join().map_err(|_| "growing trees failed")??;
                }
                Ok(())
            });
        }
        ["branches", folder, ref more @ ..] => {
            // Which species, or all of them.
            let (choice, only) = match more {
                ["many", only @ ..] => (shared_branches::MANY, only),
                only => (shared_branches::FEW, only),
            };
            let files = shared_branches::SHARED.map(|shared| shared.file);
            if let Some(wrong) = only.iter().find(|name| !files.contains(name)) {
                return Err(format!("no species is called {wrong}, only {files:?}").into());
            }
            fs::create_dir_all(folder)?;
            for shared in &shared_branches::SHARED {
                if only.is_empty() || only.contains(&shared.file) {
                    bake_branches(folder, shared, choice)?;
                }
            }
            println!("Done. Now start the game, and press F1 to change settings.");
            return Ok(());
        }
        ["floor", folder] => {
            fs::create_dir_all(folder)?;
            let baked = floor::bake();
            for shape in &baked.shapes {
                let triangles = shape.meshes.each_ref().map(|mesh| mesh.indices.len() / 3);
                let (height, radius) = (shape.height, shape.radius);
                println!("{height:.2} m tall, radius {radius:.2} m: {triangles:?} triangles");
            }
            fs::write(format!("{folder}/floor.trees"), baked.write())?;
            println!("Done. Now start the game, and press F1, then \"Foliage and debris\".");
            return Ok(());
        }
        ["ground", from, folder] => {
            let (pictures, piles) = ground_lab::bake(from)?;
            fs::write(format!("{folder}/{}", game::LAB_GROUND_FILES[0]), pictures)?;
            fs::write(format!("{folder}/{}", game::LAB_GROUND_FILES[1]), piles)?;
            println!("Done. Now start the game, and open \"Foliage and debris\" in its menu.");
            return Ok(());
        }
        ["bark", folder] => {
            bark::export(folder)?;
            println!("Done. Look at all.tga first. White and black are in heights.txt.");
            return Ok(());
        }
        ["images", folder] => {
            for kind in &species::KINDS {
                leaf_files::export(kind, folder)?;
            }
            println!(
                "Done. Copy the ones you change to assets/tree_images, each into the \
                 folder of its species, and bake the trees again."
            );
            return Ok(());
        }
        _ => {
            return Err(
                "usage: baker terrain <input> <output> <metres per unit of height>\n\
                 or: baker geology <input> <baked heights> <output>\n\
                 or: baker slides <outlines> <baked geology> <output>\n\
                 or: baker evolve <baked heights> <baked geology> <new heights> <new geology>\n\
                 or: baker trees <folder>\n\
                 or: baker branches <folder> [many] [douglas_firs] [western_hemlocks]\n\
                 or: baker images <folder>\n\
                 or: baker bark <folder>\n\
                 or: baker floor <folder>\n\
                 or: baker ground <files of the ground lab> <folder>"
                    .into(),
            );
        }
    };
    fs::write(output, &baked)?;
    println!("{} bytes", baked.len());
    Ok(())
}

/// The file with the trees of a species, with twigs from the lab.
fn bake_branches(
    folder: &str,
    shared: &shared_branches::Shared,
    choice: shared_branches::Choice,
) -> Result<(), Box<dyn Error>> {
    let kind = &species::KINDS[shared.species];
    let images = leaf_files::images(kind, leaf_files::FOLDER)?;
    let barks = bark::for_game(kind.barks);
    let file = format!("{folder}/{}.branches", shared.lab);
    let lab = fs::read(&file).map_err(|error| format!("the twig lab saves {file}: {error}"))?;
    let lab = render::BranchedTrees::read(&lab)?;
    let models = shared.models;
    let name = format!("{}_twigs", shared.file);
    let lab = Some(&lab);
    let trees = shared_branches::share(kind, models, &images, &barks, lab, choice, shared.thicker);
    shared_branches::describe(&name, &trees, kind, models, &images);
    let bytes = trees.write();
    println!("{name}.branches: {} MB", bytes.len() / 1_000_000);
    fs::write(format!("{folder}/{name}.branches"), bytes)?;
    Ok(())
}

/// Both files as they are after 300,000 years.
fn evolve(heights: &[u8], geology: &[u8]) -> Result<(Vec<u8>, Vec<u8>), Box<dyn Error>> {
    let end = geology.windows(2).position(|pair| pair == b"\n\n");
    let (names, patches) = geology.split_at(end.ok_or("the map has no list of names")?);
    let patches = &patches[2..];
    let name = |wanted: &str| {
        let mut all = names.split(|byte| *byte == b'\n');
        let at = all.position(|name| name == wanted.as_bytes());
        at.map(|at| at as u8)
            .ok_or("the map has no slides or gravel")
    };
    let new_ground = NewGround {
        slide: name("Landslide deposits")?,
        washed: name("Alluvium")?,
    };
    let units = game::units(std::str::from_utf8(names)?.split('\n'));
    let bedrock = game::bedrock(&units, patches);
    let mut land = Land::read(heights, &bedrock)?;
    land.evolve();
    println!("{} landslides", land.slides);
    let surface = land.surface(new_ground);
    let beneath = &patches[patches.len() / 2..];
    Ok((land.heights(), [names, b"\n\n", &surface, beneath].concat()))
}
