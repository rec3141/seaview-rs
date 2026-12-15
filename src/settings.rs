//! Application preferences are separate from documents and the original SeaView preferences.
use crate::{
    chrome::{Palette, palette},
    grid,
};
use eframe::egui::*;
use seaview::{Alignment, Result, align::Tool, consensus::Consensus, formats::Format, write_file};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Colors {
    Residue,
    Codon,
    Hydropathy,
    Differences,
    Plain,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Appearance {
    System,
    Light,
    Dark,
}
impl Appearance {
    pub fn apply(self, ctx: &Context) {
        ctx.set_theme(match self {
            Self::System => ThemePreference::System,
            Self::Light => ThemePreference::Light,
            Self::Dark => ThemePreference::Dark,
        });
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Preferences {
    pub theme: Appearance,
    pub zoom: f32,
    pub side: bool,
    pub colors: Colors,
    pub lowercase: bool,
    pub tiles: bool,
    pub name_width: u16,
    pub overview: bool,
    pub palette: [usize; 4],
    pub scheme: crate::residues::Scheme,
    pub consensus: Consensus,
    pub ignore_gaps: bool,
    pub full_header: bool,
    pub format: Format,
    pub aligner: Tool,
    pub scaled: bool,
    pub word: usize,
    pub keys: crate::shortcuts::Bindings,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: Appearance::System,
            zoom: 1.,
            side: true,
            colors: Colors::Residue,
            lowercase: false,
            tiles: true,
            name_width: 194,
            overview: true,
            palette: [0, 1, 2, 3],
            scheme: Default::default(),
            consensus: Consensus::default(),
            ignore_gaps: true,
            full_header: false,
            format: Format::Nexus,
            aligner: Tool::Clustal,
            scaled: true,
            word: 5,
            keys: Default::default(),
        }
    }
}

impl Preferences {
    fn location() -> Result<PathBuf> {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let base = if cfg!(target_os = "macos") {
            home.map(|h| h.join("Library/Application Support/SeaView Rust"))
        } else if cfg!(windows) {
            std::env::var_os("APPDATA")
                .map(PathBuf::from)
                .or_else(|| {
                    std::env::var_os("USERPROFILE")
                        .map(|p| PathBuf::from(p).join("AppData/Roaming"))
                })
                .map(|p| p.join("SeaView Rust"))
        } else {
            std::env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .or_else(|| home.map(|p| p.join(".config")))
                .map(|p| p.join("seaview-rs"))
        };
        Ok(base
            .ok_or("No preferences directory available")?
            .join("settings.json"))
    }
    pub fn load() -> Result<Self> {
        if cfg!(test) {
            return Ok(Self::default());
        }
        Self::load_from(&Self::location()?)
    }
    fn load_from(path: &Path) -> Result<Self> {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.to_string()),
        };
        let mut prefs: Self = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        prefs.keys.validate()?;
        prefs.zoom = prefs.zoom.clamp(0.6, 2.);
        prefs.word = prefs.word.clamp(1, 50);
        prefs.name_width = prefs.name_width.clamp(130, 360);
        prefs.consensus.threshold = prefs.consensus.threshold.clamp(1, 100);
        for (i, color) in prefs.palette.iter_mut().enumerate() {
            if *color >= 6 {
                *color = i;
            }
        }
        Ok(prefs)
    }
    fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        write_file(
            path,
            &serde_json::to_string_pretty(self).map_err(|e| e.to_string())?,
        )
    }
    pub fn default_ext(&self, a: &Alignment) -> &'static str {
        if self.format.loses_annotations(a, self.full_header) {
            return "nxs";
        }
        let spaces = a.rows.iter().any(|r| r.name.contains(char::is_whitespace));
        if spaces
            && !matches!(self.format, Format::Nexus | Format::Mase)
            && !(self.format == Format::Fasta && self.full_header)
        {
            "nxs"
        } else {
            self.format.ext()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Appearance,
    Consensus,
    Files,
    Keyboard,
}

pub struct SettingsDialog {
    helpers: bool,
    pub(crate) keys: crate::shortcuts::Editor,
    draft: Preferences,
    section: Section,
    error: Option<String>,
    sample: Alignment,
    first_site: usize,
}

impl SettingsDialog {
    pub fn new(
        prefs: Preferences,
        section: Section,
        a: &Alignment,
        selection: &[usize],
        col: usize,
    ) -> Self {
        // The preview is bounded by the visible sample, even for long alignments.
        let width = selection
            .iter()
            .map(|&i| a.rows[i].seq.len())
            .max()
            .unwrap_or_default();
        let start = col.min(width.saturating_sub(30));
        let rows = selection
            .iter()
            .map(|&i| {
                let r = &a.rows[i];
                let mut sample = seaview::Row::new("");
                sample.seq = r.seq.iter().skip(start).take(30).copied().collect();
                sample
            })
            .collect();
        Self {
            helpers: false,
            keys: Default::default(),
            draft: prefs,
            section,
            error: None,
            sample: Alignment {
                rows,
                protein: a.protein,
                ..Default::default()
            },
            first_site: start + 1,
        }
    }

    pub fn show(&mut self, ctx: &Context) -> Option<Option<Preferences>> {
        if self.helpers {
            self.helpers = !crate::helper_apps::show(ctx, None);
            return None;
        }
        let captured =
            self.section == Section::Keyboard && self.keys.capture(ctx, &mut self.draft.keys);
        let p = palette(ctx.style().visuals.dark_mode);
        let mut result = None;
        let frame = Frame::popup(&ctx.style())
            .inner_margin(22.)
            .corner_radius(15.);
        let modal = Modal::new("settings".into()).frame(frame).show(ctx, |ui| {
            ui.set_width(484.);
            ui.visuals_mut().widgets.inactive.bg_fill = p.line;
            ui.spacing_mut().slider_width = 152.;
            ui.spacing_mut().slider_rail_height = 5.;
            ui.spacing_mut().item_spacing = vec2(9., 9.);
            ui.heading("Settings");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.section, Section::Appearance, "Appearance");
                ui.selectable_value(&mut self.section, Section::Consensus, "Consensus");
                ui.selectable_value(&mut self.section, Section::Files, "Files & tools");
                ui.selectable_value(&mut self.section, Section::Keyboard, "Keyboard & Mouse");
                if self.section != Section::Keyboard {
                    self.keys.cancel()
                }
            });
            ui.separator();
            ScrollArea::vertical()
                .id_salt(format!("{:?}", self.section))
                .auto_shrink([false, self.section != Section::Keyboard])
                .max_height((ctx.screen_rect().height() - 220.).clamp(150., 350.))
                .show(ui, |ui| {
                    ui.set_min_height(if self.section == Section::Appearance {
                        324.
                    } else {
                        285.
                    });
                    match self.section {
                        Section::Appearance => self.appearance(ui, &p),
                        Section::Consensus => self.consensus(ui, &p),
                        Section::Files => self.files(ui, &p),
                        Section::Keyboard => self.keys.show(ui, &mut self.draft.keys),
                    }
                });
            ui.separator();
            if self.section == Section::Keyboard {
                self.keys.notice(ui);
            }
            if let Some(e) = &self.error {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
            ui.horizontal(|ui| {
                if ui
                    .button("Reset all")
                    .on_hover_text("Restore defaults in this panel. Apply or save to confirm.")
                    .clicked()
                {
                    self.draft = Preferences::default();
                    self.keys.cancel();
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            Button::new(RichText::new("Save defaults").color(Color32::WHITE))
                                .fill(crate::chrome::rgb(0x126ae0)),
                        )
                        .on_hover_text("Apply now and remember on launch")
                        .clicked()
                    {
                        match Preferences::location().and_then(|path| self.draft.save_to(&path)) {
                            Ok(()) => result = Some(Some(self.draft)),
                            Err(e) => {
                                self.error = Some(format!("Could not save preferences — {e}"))
                            }
                        }
                    }
                    if ui
                        .button("Apply once")
                        .on_hover_text("Use until SeaView quits")
                        .clicked()
                    {
                        result = Some(Some(self.draft));
                    }
                    if ui.button("Cancel").clicked() {
                        result = Some(None);
                    }
                });
            });
        });
        if !captured && modal.should_close() && result.is_none() {
            return Some(None);
        }
        result
    }

    fn appearance(&mut self, ui: &mut Ui, p: &Palette) {
        let prefs = &mut self.draft;
        ui.horizontal(|ui| {
            ui.label("Theme");
            themes(ui, &mut prefs.theme);
        });
        let mut percent = (prefs.zoom * 100.).round();
        if ui
            .add(
                Slider::new(&mut percent, 60.0..=200.0)
                    .step_by(10.)
                    .suffix("%")
                    .text("Sequence zoom"),
            )
            .changed()
        {
            prefs.zoom = percent / 100.;
        }
        ui.add(
            Slider::new(&mut prefs.name_width, 130..=360)
                .suffix(" pt")
                .text("Name column width"),
        );
        ui.columns(2, |columns| {
            columns[0].checkbox(&mut prefs.lowercase, "Show original letter case");
            columns[0].checkbox(&mut prefs.tiles, "Colored backgrounds");
            columns[1].checkbox(&mut prefs.side, "Sequence inspector");
            columns[1].checkbox(&mut prefs.overview, "Alignment overview");
        });
        ui.horizontal(|ui| {
            ui.label("Display");
            ui.selectable_value(&mut prefs.colors, Colors::Residue, "Residues");
            ui.selectable_value(&mut prefs.colors, Colors::Differences, "Differences");
            ui.selectable_value(&mut prefs.colors, Colors::Plain, "Plain text");
        });
        use crate::residues::{Scheme, legend};
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.;
            ui.spacing_mut().button_padding.x = 7.;
            ui.label("Palette");
            for scheme in Scheme::ALL {
                ui.selectable_value(&mut prefs.scheme, scheme, scheme.short())
                    .on_hover_text(scheme.description());
            }
        });
        legend(ui, p, prefs, false);
        if prefs.scheme == Scheme::Classic || self.sample.protein {
            legend(ui, p, prefs, true);
        }
        if prefs.scheme != Scheme::Modern {
            return;
        }
        ui.horizontal(|ui| {
            for (i, label) in ["A", "C", "G", "T / U"].iter().enumerate() {
                let color = prefs.palette[i];
                let (bg, fg) = grid::swatch(color, p);
                let button = Button::new(RichText::new(*label).monospace().color(fg).strong())
                    .fill(bg)
                    .min_size(vec2(62., 30.));
                let response = ui.add(button);
                Popup::menu(&response).show(|ui| {
                    for j in 0..6 {
                        let (bg, fg) = grid::swatch(j, p);
                        let name = ["Green", "Blue", "Gold", "Rose", "Purple", "Teal"][j];
                        if ui
                            .add(Button::new(RichText::new(name).color(fg)).fill(bg))
                            .clicked()
                        {
                            prefs.palette[i] = j;
                            ui.close();
                        }
                    }
                });
            }
            if ui.button("Reset colors").clicked() {
                prefs.palette = [0, 1, 2, 3];
            }
        });
    }
    fn consensus(&mut self, ui: &mut Ui, p: &Palette) {
        let c = &mut self.draft.consensus;
        ui.add(
            Slider::new(&mut c.threshold, 1..=100)
                .suffix("%")
                .text("Minimum agreement"),
        );
        ui.checkbox(&mut c.count_gaps, "Count gaps as a residue");
        ui.checkbox(&mut c.iupac, "Use IUPAC ambiguity symbols for DNA and RNA");
        ui.label(RichText::new("Below the threshold, unresolved sites use N for nucleotides or X for proteins. Missing sequence tails are excluded.").color(p.muted));
        ui.add_space(3.);
        let rows = self.sample.rows.len();
        if rows == 0 {
            ui.weak("Open an alignment to preview the consensus.");
            return;
        }
        let noun = if rows == 1 { "row" } else { "rows" };
        let end = self.first_site + self.sample.width().saturating_sub(1);
        ui.label(
            RichText::new(format!(
                "Preview  ·  {rows} selected {noun}  ·  sites {}–{end}",
                self.first_site
            ))
            .strong(),
        );
        let sample: String = self
            .sample
            .sites_with(*c)
            .iter()
            .map(|s| s.consensus as char)
            .collect();
        ui.label(RichText::new(sample).monospace().size(18.).color(p.blue));
        ui.label(RichText::new("The grid header uses all rows. To add a row from your selection, choose Consensus in the Edit menu.").color(p.muted));
    }
    fn files(&mut self, ui: &mut Ui, p: &Palette) {
        let prefs = &mut self.draft;
        ui.checkbox(
            &mut prefs.full_header,
            "Use the full FASTA header as the name",
        );
        ui.label(RichText::new("Applies when opening or pasting a new alignment. Otherwise the first word is the name and the rest is a note.").color(p.muted));
        ui.checkbox(
            &mut prefs.ignore_gaps,
            "Ignore gaps when searching for a motif",
        );
        ui.horizontal(|ui| {
            ui.label("Default save format");
            ComboBox::from_id_salt("format")
                .selected_text(prefs.format.ext().to_uppercase())
                .show_ui(ui, |ui| {
                    for f in Format::ALL {
                        ui.selectable_value(&mut prefs.format, f, format!("{f:?}  (.{})", f.ext()));
                    }
                });
        });
        ui.horizontal(|ui| {
            ui.label("Preferred aligner");
            ComboBox::from_id_salt("aligner")
                .selected_text(prefs.aligner.label())
                .show_ui(ui, |ui| {
                    for t in Tool::ALL {
                        ui.selectable_value(&mut prefs.aligner, t, t.label());
                    }
                });
        });
        ui.horizontal(|ui| {
            if ui.button("Helper Apps…").clicked() {
                self.helpers = true
            }
            ui.weak("Install aligners and PhyML or check their status.");
        });
        ui.checkbox(&mut prefs.scaled, "Scale trees by branch length");
        ui.add(Slider::new(&mut prefs.word, 1..=50).text("Dot plot match length"));
    }
}

pub fn themes(ui: &mut Ui, theme: &mut Appearance) {
    ui.selectable_value(theme, Appearance::System, "System");
    ui.selectable_value(theme, Appearance::Light, "Light");
    ui.selectable_value(theme, Appearance::Dark, "Dark");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preferences_round_trip_and_validate() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test/settings.json");
        assert_eq!(
            Preferences::load_from(&path).unwrap(),
            Preferences::default()
        );
        let prefs = Preferences {
            theme: Appearance::Light,
            zoom: 1.5,
            ignore_gaps: false,
            palette: [1, 3, 2, 4],
            format: Format::Mase,
            ..Preferences::default()
        };
        prefs.save_to(&path).unwrap();
        assert_eq!(Preferences::load_from(&path).unwrap(), prefs);
        fs::write(
            &path,
            r#"{"word":0,"name_width":40,"palette":[127,2,3,4],"consensus":{"threshold":105}}"#,
        )
        .unwrap();
        let fixed = Preferences::load_from(&path).unwrap();
        assert_eq!(
            (
                fixed.word,
                fixed.name_width,
                fixed.palette[0],
                fixed.consensus.threshold
            ),
            (1, 130, 0, 100)
        );
        fs::write(&path, "unreadable").unwrap();
        assert!(Preferences::load_from(&path).is_err());
    }
}
