//! The debug panels for trees and the colours of their leaves, and the trees that were
//! planted with them.

use debug_ui::egui;
use ecs::WorldPosition;
use jobs::Task;
use render::{Forest, Wind};

use crate::{
    damp,
    leaf_colors::{Color, Leaves, Palette},
    stand_ins::{LARGE_STAND, STAND, STYLES, StandIns, Style},
    trees::{self, Grown, Layout, Quality},
    world::Land,
};

/// Trees to look at, planted from the debug panel.
pub struct PlantedTrees {
    planting: Option<Task<Planted>>,
    planted: Option<Planted>,
    /// Changed by the debug panel.
    style: Style,
    /// How strongly it blows, from 0 to 1. Changed by the debug panel.
    wind: f32,
    /// How long the wind has blown.
    seconds: f64,
    /// Whether near trees have every twig, whatever their size in the picture.
    /// Changed by the debug panel.
    near: bool,
    /// See `Scene::skip_hidden`.
    pub skip_hidden: bool,
    /// How detailed trees with twigs from the lab are, and which shadows there are. Changed by
    /// the debug panel.
    pub quality: Quality,
    /// How damp the air is, for moss and lichen. Changed by the debug panel.
    damp: f32,
    grove: GroveTest,
    leaves: LeafTest,
    version: u32,
}

impl Default for PlantedTrees {
    fn default() -> Self {
        Self {
            planting: None,
            planted: None,
            style: STYLES[2].0,
            wind: trees::BREEZE,
            seconds: 0.0,
            near: true,
            skip_hidden: true,
            quality: Quality::default(),
            damp: damp::TYPICAL,
            grove: GroveTest::default(),
            leaves: LeafTest::default(),
            version: 0,
        }
    }
}

/// What the debug panel shows of the colours of leaves.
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

/// What the debug panel shows of the grove of test trees.
#[derive(Default)]
struct GroveTest {
    /// Where the camera was when it was planted, if it is there now. The other
    /// kind of trees is then shown in the same place.
    place: Option<(WorldPosition, f32)>,
    /// One of the `LAB_TREES`.
    lab_tree: usize,
    /// One of the `MODELS` or all of them, and which of the `WAYS`.
    model: (Option<usize>, usize),
    /// The one of those that stands there now, if any.
    planted: Option<Option<usize>>,
    missing_branches: Option<String>,
}

enum Planted {
    Grown(Box<Grown>),
    Crude(Box<StandIns>),
}

/// What to plant.
#[derive(Clone, Copy)]
pub enum Choice {
    Grown(Layout),
    Crude,
}

impl PlantedTrees {
    /// Call every frame, with the seconds since the last one.
    pub fn update(&mut self, seconds: f32) {
        self.seconds += f64::from(seconds);
        if let Some(planted) = self.planting.as_mut().and_then(Task::take) {
            let mut planted = planted;
            if let Planted::Grown(trees) = &mut planted {
                trees.color_leaves(&self.leaves.palette);
                // They come with the usual one. Trees from the lab's files come with their own.
                if self.quality != Quality::default() {
                    trees.set_quality(self.quality);
                }
            }
            self.planted = Some(planted);
            self.planting = None;
        }
    }

    /// Keeps the undergrowth around the camera. Call every frame.
    pub fn follow(&mut self, land: &Land, camera: &WorldPosition) {
        if let Some(Planted::Grown(trees)) = &mut self.planted {
            trees.update(&land.map, &land.patches, camera, jobs::background());
        }
    }

    /// `forest` is what `for_renderer` has returned.
    pub fn undergrowth<'a>(&'a self, forest: &Forest<'a>) -> Option<Forest<'a>> {
        match self.planted.as_ref()? {
            Planted::Grown(trees) => trees.undergrowth(forest),
            Planted::Crude(_) => None,
        }
    }

    /// Whether nothing was ever planted.
    pub fn is_new(&self) -> bool {
        self.version == 0
    }

    pub fn wind(&self) -> Wind {
        trees::wind(self.wind, self.seconds)
    }

    /// Starts to plant. `here` is where the camera is, and its yaw.
    pub fn plant(&mut self, choice: Choice, land: &Land, here: (WorldPosition, f32)) {
        self.version += 1;
        let (map, ground) = (land.map.clone(), land.patches.clone());
        let version = self.version;
        let grove = &mut self.grove;
        let (around, yaw) = match choice {
            Choice::Grown(
                Layout::Grove
                | Layout::Branches(_)
                | Layout::Shared(_)
                | Layout::LabTwigs(_)
                | Layout::Unshared(_),
            ) => *grove.place.get_or_insert(here),
            _ => {
                grove.place = None;
                here
            }
        };
        let pool = jobs::background();
        self.planting = Some(pool.start(move || match choice {
            Choice::Grown(layout) => {
                let trees = Grown::plant(&map, &ground, &around, yaw, layout, version, pool);
                Planted::Grown(Box::new(trees))
            }
            Choice::Crude => {
                Planted::Crude(Box::new(StandIns::plant(&map, &around, version, pool)))
            }
        }));
    }

    pub fn for_renderer(&self) -> Option<Forest<'_>> {
        (self.planted.as_ref())
            .map(|planted| match planted {
                Planted::Grown(trees) => trees.for_renderer(self.style.depth_first),
                Planted::Crude(trees) => trees.for_renderer(self.style),
            })
            .map(|forest| Forest {
                near_metres: if self.near {
                    forest.near_metres
                } else {
                    [0.0; 2]
                },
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

/// Tells the panel for trees apart from others.
const TREES_PANEL: &str = "trees panel";

/// Chooses trees and how they are drawn. Returns what to plant, if anything.
pub fn trees_panel(context: &egui::Context, planted: &mut PlantedTrees) -> Option<Choice> {
    let mut plant = None;
    // The rest of the screen is for its title, and for what is above it.
    let tallest = (context.content_rect().height() - 110.0).max(100.0);
    egui::Window::new("Trees")
        .id(egui::Id::unique(TREES_PANEL))
        // To the right of the camera, where small screens have room too.
        .default_pos([760.0, 60.0])
        .default_size([165.0, tallest])
        .default_open(false)
        .resizable(false)
        .show(context, |ui| {
            // A bar that is there all the time, not only below the mouse.
            ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
            egui::ScrollArea::vertical()
                .max_height(tallest)
                .show(ui, |ui| {
                    quality_controls(ui, planted);
                    ui.separator();
                    if planted.planting.is_some() {
                        ui.label("Planting...");
                    } else {
                        if ui.button("The forest of the whole world").clicked() {
                            plant = Some(Choice::Grown(Layout::World));
                        }
                        ui.separator();
                        ui.label("All shapes of one species, in front of the camera");
                        for (number, (name, _)) in trees::SPECIES.iter().enumerate() {
                            if ui.button(*name).clicked() {
                                plant = Some(Choice::Grown(Layout::Row(number)));
                            }
                        }
                        ui.separator();
                        ui.label("Douglas-firs");
                        let choices = [
                            (
                                "Plant 200,000 around the camera",
                                Choice::Grown(Layout::Firs(STAND)),
                            ),
                            (
                                "Plant 2,000,000, a little sparser",
                                Choice::Grown(Layout::Firs(LARGE_STAND)),
                            ),
                            ("Plant 200,000 crude ones, to test the speed", Choice::Crude),
                        ];
                        for (name, choice) in choices {
                            if ui.button(name).clicked() {
                                plant = Some(choice);
                            }
                        }
                        if planted.planted.is_some() && ui.button("Remove them").clicked() {
                            planted.planted = None;
                        }
                    }
                    ui.separator();
                    if let Some(layout) = grove_controls(ui, planted) {
                        plant = Some(Choice::Grown(layout));
                    }
                    ui.separator();
                    ui.label("Moss and lichen, on firs with lab twigs: from dry to very wet");
                    ui.add(egui::Slider::new(&mut planted.damp, 0.0..=1.0));
                    ui.separator();
                    ui.label("Wind");
                    ui.add(egui::Slider::new(&mut planted.wind, 0.0..=1.0));
                    ui.separator();
                    ui.label("How to draw leaves. Only crude trees have solid ones.");
                    for (style, name) in STYLES {
                        ui.radio_value(&mut planted.style, style, name);
                    }
                });
        });
    plant
}

/// Chooses how detailed trees are, and shadows with them.
fn quality_controls(ui: &mut egui::Ui, planted: &mut PlantedTrees) {
    ui.label("Quality of trees and shadows");
    ui.horizontal(|ui| {
        for (quality, name) in Quality::ALL {
            let is_chosen = planted.quality == quality;
            if ui.selectable_label(is_chosen, name).clicked() {
                planted.quality = quality;
                if let Some(Planted::Grown(trees)) = &mut planted.planted {
                    trees.set_quality(quality);
                }
            }
        }
    });
}

/// Chooses the colours of leaves. Trees that are there change at once.
pub fn leaves_panel(context: &egui::Context, planted: &mut PlantedTrees) {
    let test = &mut planted.leaves;
    let Some(Planted::Grown(trees)) = &mut planted.planted else {
        return;
    };
    egui::Window::new("Leaf colours")
        // Below the ground maps, and above the vault sites.
        .default_pos([10.0, 246.0])
        .default_size([240.0, 30.0])
        .default_open(false)
        .resizable(false)
        .show(context, |ui| {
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
            ui.separator();
            if ui.button("Save all species").clicked() {
                test.message = match test.palette.save() {
                    Ok(()) => "Saved in assets/leaf_colors.txt".to_owned(),
                    Err(error) => format!("Not saved: {error}"),
                };
            }
            ui.label(&test.message);
        });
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

/// Ways to draw the `MODELS`, and the file each needs, if any.
type Way = (
    &'static str,
    fn(Option<usize>) -> Layout,
    Option<&'static str>,
);
const WAYS: [Way; 3] = [
    ("Lab twigs", Layout::LabTwigs, Some(trees::LAB_TWIGS_FILE)),
    ("Own twigs", Layout::Shared, Some(trees::SHARED_FILE)),
    ("Old firs", Layout::Unshared, None),
];

/// Test trees around the camera. Returns what to plant, if anything.
fn grove_controls(ui: &mut egui::Ui, planted: &mut PlantedTrees) -> Option<Layout> {
    ui.checkbox(&mut planted.near, "Every twig up to 30 m away");
    ui.checkbox(&mut planted.skip_hidden, "Leave out what is hidden");
    let grove = &mut planted.grove;
    let mut layout = None;
    ui.add_enabled_ui(planted.planting.is_none(), |ui| {
        if ui.button("Douglas-firs around the camera").clicked() {
            grove.place = None;
            grove.missing_branches = None;
            layout = Some(Layout::Grove);
        }
        ui.label("Living firs with shared branches, or as they are in the forest now:");
        let name = |model: Option<usize>| model.map_or("All sizes", |at| trees::MODELS[at].name);
        egui::ComboBox::from_id_salt("model")
            .selected_text(name(grove.model.0))
            .show_ui(ui, |ui| {
                let all = (0..trees::MODELS.len()).map(Some);
                for model in std::iter::once(None).chain(all) {
                    ui.selectable_value(&mut grove.model.0, model, name(model));
                }
            });
        ui.horizontal(|ui| {
            for (number, (way, plant, file)) in WAYS.into_iter().enumerate() {
                if !ui.button(way).clicked() {
                    continue;
                }
                // Another way takes the same places, to compare them.
                if grove.planted != Some(grove.model.0) || grove.model.1 == number {
                    grove.place = None;
                }
                grove.model.1 = number;
                grove.planted = Some(grove.model.0);
                let is_missing = |file: &&str| !trees::has_experiment(file);
                grove.missing_branches = file.filter(is_missing).map(str::to_owned);
                if grove.missing_branches.is_none() {
                    layout = Some(plant(grove.model.0));
                }
            }
        });
        ui.horizontal(|ui| {
            let was = grove.lab_tree;
            egui::ComboBox::from_id_salt("lab tree")
                .selected_text(trees::LAB_TREES[was].0)
                .show_ui(ui, |ui| {
                    for (number, (name, _)) in trees::LAB_TREES.iter().enumerate() {
                        ui.selectable_value(&mut grove.lab_tree, number, *name);
                    }
                });
            if ui.button("from the tree lab").clicked() || grove.lab_tree != was {
                grove.place = None;
                let file = trees::lab_file(grove.lab_tree);
                grove.missing_branches = None;
                if trees::has_experiment(&file) {
                    layout = Some(Layout::Branches(grove.lab_tree));
                } else {
                    grove.missing_branches = Some(file);
                }
            }
        });
    });
    if let Some(file) = &grove.missing_branches {
        ui.label("This file is missing:");
        ui.monospace(trees::experiment(file));
        ui.label(
            "The twig lab saves those from the lab, and \"cargo run --release -p baker \
             branches assets/experiments\" makes those of the forest.",
        );
    }
    if let Some(Planted::Grown(trees)) = &mut planted.planted
        && let Some(change) = &mut trees.branch_change
    {
        ui.add(
            egui::Slider::new(&mut change.pixels, 50.0..=2000.0)
                .logarithmic(true)
                .text("pixels may appear"),
        );
        ui.label("Less is clearer, and takes longer.");
        ui.add(
            egui::Slider::new(&mut change.crowded, 1.0..=15.0)
                .text("m of detail in the densest stands"),
        );
    }
    layout
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trees_keep_every_twig_up_to_30_metres_away() {
        assert!(PlantedTrees::default().near);
        assert_eq!(trees::NEAR_METRES, [30.0; 2]);
    }

    #[test]
    fn the_trees_panel_fits_on_a_small_screen() {
        let context = egui::Context::default();
        let mut planted = PlantedTrees::default();
        let id = egui::Id::unique(TREES_PANEL);
        let size = egui::vec2(1280.0, 600.0);
        // It takes some frames to open and find its size.
        for frame in 0..30 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                time: Some(f64::from(frame) * 0.1),
                ..Default::default()
            };
            let output = context.run_ui(input, |ui| {
                let context = ui.ctx();
                let state = egui::collapsing_header::CollapsingState::load_with_default_open(
                    context,
                    id.with("collapsing"),
                    false,
                );
                if !state.is_open() {
                    let mut state = state;
                    state.set_open(true);
                    state.store(context);
                }
                trees_panel(context, &mut planted);
            });
            output.drop_without_applying_deltas();
        }
        let panel = context.memory(|memory| memory.area_rect(id)).unwrap();
        // Open, and all of it on the screen.
        assert!(panel.height() > 400.0, "{panel:?}");
        assert!(panel.top() >= 0.0 && panel.bottom() <= size.y, "{panel:?}");
    }
}
