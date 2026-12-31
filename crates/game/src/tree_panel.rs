//! The parts of the menu for trees and the colours of their leaves, and the trees that were
//! planted with them.

use debug_ui::egui;
use ecs::WorldPosition;
use jobs::Task;
use render::{Forest, Wind};

use crate::{
    damp,
    leaf_colors::{Color, Leaves, Palette},
    trees::{self, Grown, Layout, Quality},
    world::Land,
};

/// The trees that are there now.
pub struct PlantedTrees {
    planting: Option<Task<Grown>>,
    planted: Option<Grown>,
    /// How strongly it blows, from 0 to 1. Changed by the menu.
    wind: f32,
    /// How long the wind has blown.
    seconds: f64,
    /// How detailed trees with twigs from the lab are, and which shadows there are. Changed by
    /// the menu.
    pub quality: Quality,
    /// How damp the air is, for moss and lichen. Changed by the menu.
    damp: f32,
    /// Which of the `SPECIES` stands or would stand in a row, and which of the `LAB_TREES`.
    looks_at: [usize; 2],
    /// A file for trees from the lab that isn't there.
    missing: Option<String>,
    leaves: LeafTest,
    version: u32,
}

impl Default for PlantedTrees {
    fn default() -> Self {
        Self {
            planting: None,
            planted: None,
            wind: trees::BREEZE,
            seconds: 0.0,
            quality: Quality::default(),
            damp: damp::TYPICAL,
            looks_at: [0; 2],
            missing: None,
            leaves: LeafTest::default(),
            version: 0,
        }
    }
}

/// What the menu shows of the colours of leaves.
struct LeafTest {
    palette: Palette,
    /// The one that is being changed.
    species: usize,
    /// What happened when they were saved.
    message: String,
}

impl Default for LeafTest {
    fn default() -> Self {
        Self {
            palette: Palette::saved(),
            species: 0,
            message: String::new(),
        }
    }
}

impl PlantedTrees {
    /// Call every frame, with the seconds since the last one.
    pub fn update(&mut self, seconds: f32) {
        self.seconds += f64::from(seconds);
        if let Some(mut trees) = self.planting.as_mut().and_then(Task::take) {
            trees.color_leaves(&self.leaves.palette);
            // They come with the usual one. Trees from the lab's files come with their own.
            if self.quality != Quality::default() {
                trees.set_quality(self.quality);
            }
            self.planted = Some(trees);
            self.planting = None;
        }
    }

    /// Keeps the undergrowth around the camera. Call every frame.
    pub fn follow(&mut self, land: &Land, camera: &WorldPosition) {
        if let Some(trees) = &mut self.planted {
            trees.update(&land.map, &land.patches, camera, jobs::background());
        }
    }

    /// `forest` is what `for_renderer` has returned.
    pub fn undergrowth<'a>(&'a self, forest: &Forest<'a>) -> Option<Forest<'a>> {
        self.planted.as_ref()?.undergrowth(forest)
    }

    /// Whether nothing was ever planted.
    pub fn is_new(&self) -> bool {
        self.version == 0
    }

    pub fn wind(&self) -> Wind {
        trees::wind(self.wind, self.seconds)
    }

    /// Starts to plant. `here` is where the camera is, and its yaw.
    pub fn plant(&mut self, layout: Layout, land: &Land, here: (WorldPosition, f32)) {
        self.version += 1;
        let (map, ground) = (land.map.clone(), land.patches.clone());
        let version = self.version;
        let (around, yaw) = here;
        let pool = jobs::background();
        self.planting = Some(
            pool.start(move || Grown::plant(&map, &ground, &around, yaw, layout, version, pool)),
        );
    }

    pub fn for_renderer(&self) -> Option<Forest<'_>> {
        let forest = self.planted.as_ref()?.for_renderer(false);
        Some(Forest {
            wind: self.wind(),
            // Less than 0 for trees without any.
            tufts: if forest.tufts < 0.0 {
                forest.tufts
            } else {
                self.damp
            },
            ..forest
        })
    }
}

/// Chooses how detailed trees are, and shadows with them.
pub fn quality_controls(ui: &mut egui::Ui, planted: &mut PlantedTrees) {
    ui.label("Quality of trees and shadows");
    ui.horizontal(|ui| {
        for (quality, name) in Quality::ALL {
            let is_chosen = planted.quality == quality;
            if ui.selectable_label(is_chosen, name).clicked() {
                planted.quality = quality;
                if let Some(trees) = &mut planted.planted {
                    trees.set_quality(quality);
                }
            }
        }
    });
    let change = planted.planted.as_mut();
    if let Some(change) = change.and_then(|trees| trees.branch_change.as_mut()) {
        let slider = egui::Slider::new(&mut change.crowded, 1.0..=15.0).suffix(" m");
        ui.add(slider.text("detail in the densest stands"));
    }
}

/// Wind, and how damp the air is.
pub fn weather_controls(ui: &mut egui::Ui, planted: &mut PlantedTrees) {
    ui.add(egui::Slider::new(&mut planted.damp, 0.0..=1.0).text("moss and leafy lichen on trees"))
        .on_hover_text("From dry to very wet air. Only on species with twigs from the lab. Hanging lichen follows the altitude instead.");
    ui.add(egui::Slider::new(&mut planted.wind, 0.0..=1.0).text("wind"));
}

/// Shows every shape of a species, or a tree from the lab. Returns what to plant, if anything.
pub fn one_species(ui: &mut egui::Ui, planted: &mut PlantedTrees) -> Option<Layout> {
    if planted.planting.is_some() {
        ui.label("Planting...");
        return None;
    }
    let mut layout = None;
    let [species, lab_tree] = &mut planted.looks_at;
    ui.horizontal(|ui| {
        choice(ui, "row", species, &trees::SPECIES.map(|(name, _)| name));
        if ui.button("All shapes in a row").clicked() {
            layout = Some(Layout::Row(*species));
        }
    });
    ui.horizontal(|ui| {
        choice(ui, "lab", lab_tree, &trees::LAB_TREES.map(|(name, _)| name));
        if ui.button("From the twig lab").clicked() {
            layout = Some(Layout::Branches(*lab_tree));
        }
    });
    if ui.button("Back to the forest").clicked() {
        layout = Some(Layout::World);
    }
    if let Some(chosen) = layout {
        planted.missing = None;
        if let Layout::Branches(number) = chosen {
            let file = trees::lab_file(number);
            if !trees::has_experiment(&file) {
                planted.missing = Some(file);
                layout = None;
            }
        }
    }
    if let Some(file) = &planted.missing {
        ui.label("This file is missing. The twig lab saves it:");
        ui.monospace(trees::experiment(file));
    }
    layout
}

/// A list to choose one of these names from.
fn choice(ui: &mut egui::Ui, id: &str, chosen: &mut usize, names: &[&str]) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(names[*chosen])
        .show_ui(ui, |ui| {
            for (number, name) in names.iter().enumerate() {
                ui.selectable_value(chosen, number, *name);
            }
        });
}

/// Chooses the colours of leaves. Trees that are there change at once.
pub fn leaf_colors(ui: &mut egui::Ui, planted: &mut PlantedTrees) {
    let test = &mut planted.leaves;
    let Some(trees) = &mut planted.planted else {
        ui.label("The trees are still being planted.");
        return;
    };
    let is_here = |species: usize| trees.leaf_averages[species].is_some();
    if !is_here(test.species) {
        test.species = (0..trees::SPECIES.len())
            .find(|species| is_here(*species))
            .unwrap_or(0);
    }
    egui::ComboBox::from_id_salt("species")
        .selected_text(trees::SPECIES[test.species].0)
        .show_ui(ui, |ui| {
            for (number, (name, _)) in trees::SPECIES.iter().enumerate() {
                if is_here(number) {
                    ui.selectable_value(&mut test.species, number, *name);
                }
            }
        });
    let Some(average) = trees.leaf_averages[test.species] else {
        ui.label("No leaves here.");
        return;
    };
    if leaf_controls(ui, &mut test.palette.0[test.species], average) {
        trees.color_leaves(&test.palette);
        test.message.clear();
    }
    if ui.button("Save all species").clicked() {
        test.message = match test.palette.save() {
            Ok(()) => "Saved in assets/leaf_colors.txt".to_owned(),
            Err(error) => format!("Not saved: {error}"),
        };
    }
    ui.label(&test.message);
}

/// Returns whether anything changed. `average` is the colour in the pictures.
fn leaf_controls(ui: &mut egui::Ui, chosen: &mut Option<Leaves>, average: Color) -> bool {
    let before = *chosen;
    let mut leaves = before.unwrap_or(Leaves::plain(average));
    let old = leaves;
    let parts = [
        (&mut leaves.near_branch, "Near the branch"),
        (&mut leaves.tips, "At the tips"),
        (&mut leaves.top, "Treetop"),
    ];
    for (color, name) in parts {
        ui.horizontal(|ui| {
            ui.color_edit_button_srgb(color);
            ui.label(name);
            let [red, green, blue] = color;
            ui.monospace(format!("{red} {green} {blue}"));
        });
    }
    ui.add(
        egui::Slider::new(&mut leaves.top_percent, 0..=100)
            .suffix(" %")
            .text("treetop"),
    );
    if leaves != old {
        *chosen = Some(leaves);
    }
    if chosen.is_some() && ui.button("Back to the pictures' colour").clicked() {
        *chosen = None;
    }
    *chosen != before
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trees_keep_every_twig_up_to_30_metres_away() {
        assert_eq!(trees::NEAR_METRES, [30.0; 2]);
    }
}
