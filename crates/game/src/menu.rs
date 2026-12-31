//! The menu on the screen: one window with a tab for each kind of setting. F1 or the backtick
//! key opens it. What belongs to one feature is in the file of that feature.

use debug_ui::egui;
use render::Resolution;
use sim::{Clock, Patch};

use crate::{
    exposure::{self, ExposureTest},
    floor::{self, Floor},
    fly_camera::FlyCamera,
    ground::Layers,
    mist::{self, MistTest},
    panels,
    shadows::{self, ShadowTest},
    sites::Sites,
    tree_panel::{self, PlantedTrees},
    trees::Layout,
    world::Place,
};

/// Wide enough for the longest line. All tabs are as wide, so that they don't jump.
const WIDTH: f32 = 360.0;
/// So much of the screen's height is for the title, the tabs and what is above the window.
const AROUND: f32 = 90.0;
const NAME: &str = "menu";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Video,
    Foliage,
    Lighting,
    World,
}

impl Tab {
    const ALL: [(Self, &str); 4] = [
        (Self::Video, "Video settings"),
        (Self::Foliage, "Foliage and debris"),
        (Self::Lighting, "Lighting"),
        (Self::World, "World"),
    ];
}

/// Everything that the menu shows or changes.
pub struct Settings<'a> {
    pub trees: &'a mut PlantedTrees,
    pub floor: &'a mut Floor,
    pub shadows: &'a mut ShadowTest,
    pub mist: &'a mut MistTest,
    pub exposure: &'a mut ExposureTest,
    pub background: &'a mut [u8; 3],
    pub resolution: &'a mut Resolution,
    pub smooth: &'a mut bool,
    pub estimate_deck: &'a mut bool,
    pub camera: &'a mut FlyCamera,
    pub overlay: &'a mut Option<Layers>,
    pub grid_lines: &'a mut bool,
    pub clock: Clock,
    /// The ground below the camera and its name. `None` while the world is being made.
    pub below: Option<(Patch, &'a str)>,
    /// `None` as long as the ground.
    pub sites: Option<&'a Sites>,
}

/// What was clicked and has to happen after the menu is drawn.
#[derive(Default)]
pub struct Wanted {
    pub plant: Option<Layout>,
    pub jump_to: Option<Place>,
}

/// Adds what was clicked to `wanted`, because egui sometimes runs this twice for one frame, and
/// only the first time has the click.
pub fn show(context: &egui::Context, tab: &mut Tab, settings: &mut Settings, wanted: &mut Wanted) {
    let tallest = (context.content_rect().height() - AROUND).max(100.0);
    egui::Window::new("Settings")
        .id(egui::Id::unique(NAME))
        // To the right of the frame graph.
        .default_pos([450.0, 10.0])
        .default_width(WIDTH)
        .resizable(false)
        .show(context, |ui| {
            ui.set_width(WIDTH);
            ui.horizontal(|ui| {
                for (choice, name) in Tab::ALL {
                    ui.selectable_value(tab, choice, name);
                }
            });
            ui.separator();
            // A bar that is there all the time, not only below the mouse.
            ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
            egui::ScrollArea::vertical()
                // Each tab remembers how far down it was.
                .id_salt(*tab as usize)
                .max_height(tallest)
                .auto_shrink([false, true])
                .show(ui, |ui| match *tab {
                    Tab::Video => video(ui, settings),
                    Tab::Foliage => wanted.plant = foliage(ui, settings).or(wanted.plant),
                    Tab::Lighting => lighting(ui, settings),
                    Tab::World => wanted.jump_to = world(ui, settings).or(wanted.jump_to),
                });
        });
}

/// A part that is folded away until it is clicked. Tests see what is in it.
fn section(title: &str) -> egui::CollapsingHeader<'_> {
    egui::CollapsingHeader::new(title).default_open(cfg!(test))
}

fn video(ui: &mut egui::Ui, settings: &mut Settings) {
    tree_panel::quality_controls(ui, settings.trees);
    ui.separator();
    panels::picture(ui, settings.resolution, settings.smooth);
    ui.separator();
    panels::deck(ui, settings.estimate_deck, settings.resolution);
}

fn foliage(ui: &mut egui::Ui, settings: &mut Settings) -> Option<Layout> {
    floor::controls(ui, settings.floor);
    ui.separator();
    tree_panel::weather_controls(ui, settings.trees);
    floor::wind_control(ui, settings.floor);
    ui.separator();
    section("Leaf colours").show(ui, |ui| tree_panel::leaf_colors(ui, settings.trees));
    let looks =
        section("Look at one species").show(ui, |ui| tree_panel::one_species(ui, settings.trees));
    looks.body_returned.flatten()
}

fn lighting(ui: &mut egui::Ui, settings: &mut Settings) {
    exposure::controls(ui, settings.exposure);
    ui.separator();
    shadows::controls(ui, settings.shadows);
    ui.separator();
    let height = settings.camera.position().metres()[1] as f32;
    let has_shadows = settings.shadows.for_renderer().is_some();
    mist::controls(ui, settings.mist, height, has_shadows);
    ui.separator();
    section("Light of sky, shade and leaves")
        .show(ui, |ui| shadows::fine_tuning(ui, settings.shadows));
    section("Colour of the horizon").show(ui, |ui| panels::background(ui, settings.background));
}

fn world(ui: &mut egui::Ui, settings: &mut Settings) -> Option<Place> {
    let mut jump_to = panels::camera(ui, settings.clock, settings.camera);
    ui.separator();
    section("Maps of the ground").show(ui, |ui| {
        let [x, _, z] = settings.camera.position().metres();
        let conditions = settings.floor.describe([x, z].map(|at| at as f32));
        panels::ground(ui, settings.below, conditions, settings.overlay);
        ui.checkbox(settings.grid_lines, "Grid lines every 1 m and 100 m");
    });
    if let Some(sites) = settings.sites {
        section("Vault sites").show(ui, |ui| panels::sites(ui, sites, &mut jump_to));
    }
    section("Keys").show(ui, panels::keys);
    jump_to
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BACKGROUND, world::PLACES};

    /// The menu on a screen of this size, with everything in it open.
    struct Screen {
        context: egui::Context,
        size: egui::Vec2,
        tab: Tab,
        frames: u32,
    }

    impl Screen {
        fn new(size: [f32; 2], tab: Tab) -> Self {
            Self {
                context: egui::Context::default(),
                size: size.into(),
                tab,
                frames: 0,
            }
        }

        /// One frame. `then` gets the settings after it.
        fn frame(&mut self, events: Vec<egui::Event>, then: impl FnOnce(&mut Settings, Wanted)) {
            let mut settings = Settings {
                trees: &mut PlantedTrees::default(),
                floor: &mut Floor::default(),
                shadows: &mut ShadowTest::default(),
                mist: &mut MistTest::default(),
                exposure: &mut ExposureTest::default(),
                background: &mut BACKGROUND.clone(),
                resolution: &mut panels::USUAL_RESOLUTION.clone(),
                smooth: &mut true,
                estimate_deck: &mut false,
                camera: &mut FlyCamera::new(&PLACES[0]),
                overlay: &mut None,
                grid_lines: &mut false,
                clock: sim::Simulation::default().clock(),
                below: None,
                sites: None,
            };
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.size)),
                time: Some(f64::from(self.frames) * 0.1),
                events,
                ..Default::default()
            };
            self.frames += 1;
            let mut wanted = Wanted::default();
            let output = self.context.run_ui(input, |ui| {
                show(ui.ctx(), &mut self.tab, &mut settings, &mut wanted);
            });
            output.drop_without_applying_deltas();
            then(&mut settings, wanted);
        }

        /// It takes some frames to find its size.
        fn settle(&mut self) {
            for _ in 0..30 {
                self.frame(Vec::new(), |_, _| {});
            }
        }

        fn window(&self) -> egui::Rect {
            let window = (self.context).memory(|memory| memory.area_rect(egui::Id::unique(NAME)));
            window.unwrap()
        }
    }

    #[test]
    fn every_tab_fits_on_a_small_screen() {
        for size in [[1280.0, 600.0], [960.0, 400.0]] {
            for (tab, _) in Tab::ALL {
                let mut screen = Screen::new(size, tab);
                screen.settle();
                let window = screen.window();
                assert!(window.height() > 100.0, "{tab:?}: {window:?}");
                assert!(
                    window.top() >= 0.0 && window.bottom() <= size[1],
                    "{tab:?}: {window:?}"
                );
                assert!(window.right() <= size[0], "{tab:?}: {window:?}");
                // The tabs are in one row, without making it wider.
                assert!(window.width() < WIDTH + 40.0, "{tab:?}: {window:?}");
            }
        }
    }

    #[test]
    fn looking_at_a_tab_changes_nothing() {
        for (tab, _) in Tab::ALL {
            let mut screen = Screen::new([1280.0, 720.0], tab);
            screen.settle();
            assert_eq!(screen.tab, tab);
            screen.frame(Vec::new(), |settings, wanted| {
                assert!(wanted.plant.is_none() && wanted.jump_to.is_none());
                assert_eq!(*settings.background, BACKGROUND);
                assert_eq!(*settings.resolution, panels::USUAL_RESOLUTION);
                assert_eq!(
                    settings.shadows.for_renderer(),
                    ShadowTest::default().for_renderer()
                );
                assert_eq!(settings.mist.for_renderer(), None);
                assert_eq!(
                    settings.exposure.for_renderer(),
                    ExposureTest::default().for_renderer()
                );
                assert!(!settings.floor.is_shown && !*settings.grid_lines && *settings.smooth);
            });
        }
    }

    #[test]
    fn the_mouse_chooses_a_tab() {
        let mut screen = Screen::new([1280.0, 720.0], Tab::Video);
        screen.settle();
        // In the row of tabs, near the right edge: the last one.
        let pos = screen.window().right_top() + egui::vec2(-35.0, 52.0);
        screen.frame(vec![egui::Event::PointerMoved(pos)], |_, _| {});
        screen.frame(Vec::new(), |_, _| {});
        // So the click doesn't go to the camera.
        assert!(screen.context.egui_wants_pointer_input());
        for pressed in [true, false] {
            let click = egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            screen.frame(vec![click], |_, _| {});
        }
        assert_eq!(screen.tab, Tab::World);
    }

    #[test]
    fn keys_choose_a_tab() {
        let mut screen = Screen::new([1280.0, 720.0], Tab::Video);
        screen.settle();
        let mut press = |key| {
            for pressed in [true, false] {
                let event = egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                };
                screen.frame(vec![event], |_, _| {});
            }
        };
        // The arrow that folds the menu away, its title bar, then the first and second tab.
        for _ in 0..4 {
            press(egui::Key::Tab);
        }
        press(egui::Key::Space);
        assert_eq!(screen.tab, Tab::Foliage);
    }
}
