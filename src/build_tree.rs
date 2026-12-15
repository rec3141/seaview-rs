use eframe::egui::*;
use seaview::inference::{Config, Method, Model};
#[derive(Default)]
pub struct Options {
    helpers: bool,
    pub cfg: Config,
    pub rows: bool,
    pub sites: bool,
}
impl Options {
    pub fn show(
        &mut self,
        ctx: &Context,
        protein: bool,
        total: usize,
        selected: usize,
        marked: usize,
    ) -> Option<bool> {
        if self.helpers {
            self.helpers = !crate::helper_apps::show(ctx, Some(seaview::helpers::Helper::Phyml));
            return None;
        }
        let mut run = None;
        let modal = Modal::new("inference".into())
            .frame(
                Frame::popup(&ctx.style())
                    .inner_margin(20.)
                    .corner_radius(14.),
            )
            .show(ctx, |ui| {
                self.controls(ui, protein, total, selected, marked, &mut run)
            });
        if modal.should_close() {
            Some(false)
        } else {
            run
        }
    }

    fn controls(
        &mut self,
        ui: &mut Ui,
        protein: bool,
        total: usize,
        selected: usize,
        marked: usize,
        run: &mut Option<bool>,
    ) {
        let c = &mut self.cfg;
        ui.set_width(472.);
        ui.spacing_mut().item_spacing.y = 10.;
        ui.heading("Build a tree");
        ui.horizontal(|ui| {
            for (method, title) in [
                (Method::NeighborJoining, "Neighbor joining"),
                (Method::BioNJ, "BioNJ"),
                (Method::Parsimony, "Parsimony"),
                (Method::PhyML, "PhyML"),
            ] {
                ui.selectable_value(&mut c.method, method, title);
            }
        });
        ui.separator();
        match c.method {
            Method::NeighborJoining | Method::BioNJ => {
                if !Model::available(protein).contains(&c.model) {
                    c.model = Model::Observed
                }
                ui.horizontal(|ui| {
                    ui.label("Distance");
                    for &model in Model::available(protein) {
                        ui.selectable_value(&mut c.model, model, format!("{model:?}"));
                    }
                });
                ui.weak("Pairwise deletion excludes gaps and ambiguous calls in each comparison.");
            }
            Method::Parsimony => {
                ui.label("Stepwise addition with unordered Fitch scoring. Up to 100 rows. Ties use input order.");
            }
            Method::PhyML => {
                let models: &[&'static str] = if protein {
                    &["LG", "WAG", "JTT", "Dayhoff"]
                } else {
                    &["HKY85", "GTR", "K80", "JC69", "TN93"]
                };
                if !models.contains(&c.ml_model) {
                    c.ml_model = models[0]
                }
                ui.horizontal(|ui| {
                    ui.label("Model");
                    for &m in models {
                        ui.selectable_value(&mut c.ml_model, m, m);
                    }
                });
                ui.horizontal(|ui| {
                    if ui.button("Helper Apps…").clicked() {
                        self.helpers = true
                    }
                    ui.weak("Each PhyML replicate runs separately.");
                });
            }
        }
        ui.separator();
        ui.label(RichText::new("Input").strong());
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.rows, format!("Selected rows only ({selected})"));
            if marked > 0 {
                ui.checkbox(&mut self.sites, format!("Marked sites only ({marked})"));
            } else {
                self.sites = false
            }
        });
        ui.checkbox(&mut c.complete, "Use only columns with complete data");
        ui.separator();
        ui.label(RichText::new("Branch support").strong());
        ui.horizontal(|ui| {
            ui.label("Bootstrap replicates");
            ui.add(DragValue::new(&mut c.replicates).range(0..=10000));
            for n in [0, 100, 1000] {
                ui.selectable_value(
                    &mut c.replicates,
                    n,
                    if n == 0 { "Off".into() } else { n.to_string() },
                );
            }
        });
        if c.replicates > 0 {
            c.alrt = false;
            ui.horizontal(|ui| {
                ui.label("Seed");
                ui.add(DragValue::new(&mut c.seed));
                ui.checkbox(&mut c.transfer, "Transfer bootstrap expectation");
            });
        } else if c.method == Method::PhyML {
            ui.checkbox(&mut c.alrt, "SH-like approximate likelihood ratio test");
        }
        ui.separator();
        ui.horizontal(|ui| {
            let valid = c.validate_rows(if self.rows { selected } else { total });
            if ui
                .add_enabled(valid.is_ok(), Button::new("Build tree"))
                .clicked()
            {
                if c.method == Method::PhyML && seaview::helpers::Helper::Phyml.find().is_none() {
                    self.helpers = true
                } else {
                    *run = Some(true)
                }
            }
            if ui.button("Cancel").clicked() {
                *run = Some(false)
            }
            if let Err(reason) = valid {
                ui.label(reason);
            }
        });
    }
}
