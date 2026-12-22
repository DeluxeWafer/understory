//! The performance budgets from CLAUDE.md. Only Ales changes these numbers.

/// Which of the two target machines to measure against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    /// Steam Deck, 30 frames per second.
    Floor,
    /// Ryzen 7 5800X3D with an RX 6600 XT, 60 frames per second.
    Reference,
}

impl Tier {
    /// The time available for one whole frame, in milliseconds.
    pub fn frame_ms(self) -> f32 {
        match self {
            Tier::Floor => 33.3,
            Tier::Reference => 16.6,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Processor {
    Cpu,
    Gpu,
}

/// A part of the frame with its own time budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Culling,
    Terrain,
    Foliage,
    Shadows,
    LightingSkyFog,
    Characters,
    WaterParticles,
    PostProcessing,
    Ui,
    GameLogic,
    Physics,
    WildlifeAi,
    Ecology,
    Animation,
    RenderPrep,
    Audio,
}

/// One row of the budget table.
pub struct Budget {
    pub stage: Stage,
    pub processor: Processor,
    /// At most 11 characters, so that it fits the on-screen table.
    pub name: &'static str,
    /// CLAUDE.md gives CPU budgets for the reference machine only.
    floor_ms: Option<f32>,
    reference_ms: f32,
}

const fn gpu(stage: Stage, name: &'static str, floor_ms: f32, reference_ms: f32) -> Budget {
    Budget {
        stage,
        processor: Processor::Gpu,
        name,
        floor_ms: Some(floor_ms),
        reference_ms,
    }
}

const fn cpu(stage: Stage, name: &'static str, reference_ms: f32) -> Budget {
    Budget {
        stage,
        processor: Processor::Cpu,
        name,
        floor_ms: None,
        reference_ms,
    }
}

/// Every stage, in the same order as the `Stage` enum.
pub const BUDGETS: [Budget; 16] = [
    gpu(Stage::Culling, "CULLING", 1.0, 0.5),
    gpu(Stage::Terrain, "TERRAIN", 2.0, 1.0),
    gpu(Stage::Foliage, "FOLIAGE", 8.0, 4.0),
    gpu(Stage::Shadows, "SHADOWS", 5.0, 2.5),
    gpu(Stage::LightingSkyFog, "LIGHT/SKY", 4.0, 2.0),
    gpu(Stage::Characters, "CHARACTERS", 2.0, 1.0),
    gpu(Stage::WaterParticles, "WATER", 2.0, 1.0),
    gpu(Stage::PostProcessing, "POST", 3.5, 1.5),
    gpu(Stage::Ui, "UI", 0.5, 0.3),
    cpu(Stage::GameLogic, "GAME LOGIC", 1.0),
    cpu(Stage::Physics, "PHYSICS", 2.0),
    cpu(Stage::WildlifeAi, "WILDLIFE AI", 2.5),
    cpu(Stage::Ecology, "ECOLOGY", 1.0),
    cpu(Stage::Animation, "ANIMATION", 1.5),
    cpu(Stage::RenderPrep, "RENDER PREP", 1.0),
    cpu(Stage::Audio, "AUDIO", 0.5),
];

impl Budget {
    pub fn ms(&self, tier: Tier) -> Option<f32> {
        match tier {
            Tier::Floor => self.floor_ms,
            Tier::Reference => Some(self.reference_ms),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn total(processor: Processor, tier: Tier) -> f32 {
        BUDGETS
            .iter()
            .filter(|budget| budget.processor == processor)
            .filter_map(|budget| budget.ms(tier))
            .sum()
    }

    #[test]
    fn table_is_in_enum_order() {
        for (index, budget) in BUDGETS.iter().enumerate() {
            assert_eq!(budget.stage as usize, index);
        }
    }

    #[test]
    fn stages_plus_reserve_fill_the_frame() {
        // The reserves are the ones listed in CLAUDE.md.
        let close = |a: f32, b: f32| (a - b).abs() < 0.01;
        assert!(close(total(Processor::Gpu, Tier::Floor) + 5.3, 33.3));
        assert!(close(total(Processor::Gpu, Tier::Reference) + 2.8, 16.6));
        assert!(close(total(Processor::Cpu, Tier::Reference) + 7.1, 16.6));
    }

    #[test]
    fn names_fit_the_on_screen_table() {
        assert!(BUDGETS.iter().all(|budget| budget.name.len() <= 11));
    }
}
