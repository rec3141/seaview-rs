//! One installer queue per workspace, shared by document tabs and settings.
use eframe::egui::*;
use seaview::helpers::{self, Binary, Helper, Installer};
use std::sync::{Arc, Mutex};

#[derive(Default, Clone)]
enum Status {
    #[default]
    Checking,
    Missing,
    Ready(Binary),
    Failed(String),
}

#[derive(Default, Clone)]
struct State {
    rows: [Status; 4],
    progress: Option<String>,
    started: bool,
    installing: bool,
}

impl State {
    fn missing(&self) -> Vec<usize> {
        self.rows
            .iter()
            .enumerate()
            .filter_map(|(i, s)| matches!(s, Status::Missing | Status::Failed(_)).then_some(i))
            .collect()
    }
}

type Shared = Arc<Mutex<State>>;
fn shared(ctx: &Context) -> Shared {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Shared>(Id::new("helper-installations"))
            .clone()
    })
}

fn start(ctx: &Context, queue: Option<Vec<usize>>) {
    let shared = shared(ctx);
    {
        let mut state = shared.lock().unwrap();
        if state.progress.is_some() {
            return;
        }
        state.started = true;
        state.installing = queue.is_some();
        state.progress = Some(
            if queue.is_some() {
                "Preparing installer…"
            } else {
                state.rows = Default::default();
                "Checking installed apps…"
            }
            .into(),
        );
    }
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let update = |i: usize, status| {
            shared.lock().unwrap().rows[i] = status;
            ctx.request_repaint()
        };
        if let Some(queue) = queue {
            let installer = Installer::new();
            for (pos, &i) in queue.iter().enumerate() {
                let helper = Helper::ALL[i];
                shared.lock().unwrap().progress = Some(format!(
                    "Installing {}  ·  {} of {}",
                    helper.label(),
                    pos + 1,
                    queue.len()
                ));
                ctx.request_repaint();
                let result = match &installer {
                    Ok(installer) => installer.install(helper),
                    Err(e) => Err(e.clone()),
                };
                update(
                    i,
                    match result {
                        Ok(binary) => Status::Ready(binary),
                        Err(e) => Status::Failed(e),
                    },
                );
            }
        } else {
            for (i, h) in Helper::ALL.into_iter().enumerate() {
                update(
                    i,
                    match h.find() {
                        None => Status::Missing,
                        Some(binary) => match h.verify(&binary) {
                            Ok(()) => Status::Ready(binary),
                            Err(e) => Status::Failed(e),
                        },
                    },
                );
            }
        }
        shared.lock().unwrap().progress = None;
        ctx.request_repaint();
    });
}

pub fn indicator(ui: &mut Ui) -> bool {
    let shared = shared(ui.ctx());
    let progress = {
        let state = shared.lock().unwrap();
        state.progress.clone().filter(|_| state.installing)
    };
    if let Some(progress) = progress {
        ui.spinner();
        ui.button("Helper Apps…").on_hover_text(progress).clicked()
    } else {
        false
    }
}

fn row(ui: &mut Ui, index: usize, status: &Status, available: bool) {
    let helper = Helper::ALL[index];
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.strong(helper.label());
            ui.weak(match helper {
                Helper::Aligner(seaview::align::Tool::Clustal) => "Alignment and profiles",
                Helper::Aligner(_) => "Multiple sequence alignment",
                Helper::Phyml => "Maximum likelihood trees",
            });
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| match status {
            Status::Ready(b) => {
                ui.label(if b.managed {
                    "Installed by SeaView"
                } else {
                    "Already installed"
                })
                .on_hover_text(b.path.display().to_string());
            }
            Status::Checking => {
                ui.weak("Checking…");
            }
            Status::Missing | Status::Failed(_) => {
                if ui.add_enabled(available, Button::new("Install")).clicked() {
                    start(ui.ctx(), Some(vec![index]))
                }
            }
        });
    });
    if let Status::Failed(e) = status {
        ui.colored_label(ui.visuals().error_fg_color, e);
    }
    ui.separator();
}

pub fn show(ctx: &Context, requested: Option<Helper>) -> bool {
    let shared = shared(ctx);
    if !shared.lock().unwrap().started {
        start(ctx, None)
    }
    let state = shared.lock().unwrap().clone();
    let busy = state.progress.is_some();
    let directory = helpers::directory();
    let available = !busy && directory.is_ok();
    let missing = state.missing();
    let mut done = false;
    let frame = Frame::popup(&ctx.style())
        .inner_margin(22.)
        .corner_radius(15.);
    let modal = Modal::new("helpers".into()).frame(frame).show(ctx, |ui| {
        ui.set_width(498.);
        ui.spacing_mut().item_spacing = vec2(9., 9.);
        ui.heading("Helper Apps");
        if let Some(h) = requested {
            ui.label(format!("This operation requires {}. Run it again after installation.", h.label()));
        } else {
            ui.label("Use existing tools or install a private copy for your account.");
        }
        ui.separator();
        let max_height = (ctx.screen_rect().height() - 270.).clamp(155., 345.);
        ScrollArea::vertical().max_height(max_height).show(ui, |ui| {
            for (i, status) in state.rows.iter().enumerate() {
                row(ui, i, status, available);
            }
            match &directory {
                Ok(dir) => {
                    ui.weak("SeaView downloads micromamba and verified packages from conda-forge and Bioconda. No administrator password required.")
                        .on_hover_text(dir.display().to_string());
                }
                Err(msg) => {ui.weak(msg);}
            }
        });
        if let Some(progress) = &state.progress {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(progress);
            });
        }
        ui.horizontal(|ui| {
            if !missing.is_empty() && directory.is_ok()
                && ui.add_enabled(available, Button::new("Install all missing")).clicked()
            {
                start(ctx, Some(missing));
            }
            if ui.add_enabled(!busy, Button::new("Check again")).clicked() {
                start(ctx, None)
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let label = if busy { "Run in background" } else { "Done" };
                done = ui.button(label).clicked()
            });
        });
    });
    done || modal.should_close()
}
