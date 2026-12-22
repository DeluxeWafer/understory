//! The connection to the Tracy viewer. Without the `tracy` feature everything
//! in here does nothing and compiles away.

#[cfg(feature = "tracy")]
mod imp {
    use crate::budget::{BUDGETS, Processor, Stage};
    use tracy_client::{Client, PlotName};

    /// Shows up in Tracy as a bar that lasts until this value is dropped.
    pub type Zone = Option<tracy_client::Span>;

    #[macro_export]
    macro_rules! zone {
        ($name:literal) => {
            $crate::tracy_client::Client::running()
                .map(|client| client.span($crate::tracy_client::span_location!($name), 0))
        };
    }

    pub struct Tracy {
        client: Client,
        stage_plots: [PlotName; BUDGETS.len()],
        gpu_total: PlotName,
    }

    impl Tracy {
        pub fn start() -> Self {
            Self {
                client: Client::start(),
                stage_plots: BUDGETS.map(|budget| {
                    let processor = match budget.processor {
                        Processor::Cpu => "CPU",
                        Processor::Gpu => "GPU",
                    };
                    // Tracy keeps names forever, so they are deliberately
                    // never freed. This runs once, at startup.
                    PlotName::new_leak(format!("{processor} {} (ms)", budget.name))
                }),
                gpu_total: PlotName::new_leak("GPU TOTAL (ms)".into()),
            }
        }

        pub fn end_frame(&self) {
            self.client.frame_mark();
        }

        pub fn plot_stage(&self, stage: Stage, ms: f32) {
            self.client
                .plot(self.stage_plots[stage as usize], f64::from(ms));
        }

        pub fn plot_gpu_total(&self, ms: f32) {
            self.client.plot(self.gpu_total, f64::from(ms));
        }
    }
}

#[cfg(not(feature = "tracy"))]
mod imp {
    use crate::budget::Stage;

    /// Stands in for a Tracy zone when Tracy isn't compiled in.
    pub struct Zone;

    #[macro_export]
    macro_rules! zone {
        ($name:literal) => {
            $crate::Zone
        };
    }

    pub struct Tracy;

    impl Tracy {
        pub fn start() -> Self {
            Self
        }
        pub fn end_frame(&self) {}
        pub fn plot_stage(&self, _: Stage, _: f32) {}
        pub fn plot_gpu_total(&self, _: f32) {}
    }
}

pub use imp::{Tracy, Zone};
