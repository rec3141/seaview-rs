//! Logical keys are shared between the dispatcher, menu hints and shortcut editor.
use crate::app::{Action, Action::*, Tab};
use crate::settings::Section;
use eframe::egui::{
    Button, Context, Event, Grid, Key, Modal, Modifiers, RichText, ScrollArea, TextEdit, Ui, vec2,
};
use serde::{Deserialize, Serialize};

const CMD: u8 = 1;
const SHIFT: u8 = 2;
const ALT: u8 = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Chord {
    #[serde(serialize_with = "save_key", deserialize_with = "load_key")]
    key: Key,
    mods: u8,
}
fn save_key<S: serde::Serializer>(key: &Key, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(key.name())
}
fn load_key<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Key, D::Error> {
    Key::from_name(&String::deserialize(d)?).ok_or_else(|| serde::de::Error::custom("Unknown key"))
}
impl Chord {
    pub fn new(key: Key, m: Modifiers) -> Self {
        let mods =
            u8::from(m.command) | if m.shift { SHIFT } else { 0 } | if m.alt { ALT } else { 0 };
        match key {
            Key::Plus | Key::Equals if m.command || m.shift || key == Key::Plus => Self {
                key: Key::Plus,
                mods: mods & !SHIFT,
            },
            Key::OpenCurlyBracket => Self {
                key: Key::OpenBracket,
                mods: mods | SHIFT,
            },
            Key::CloseCurlyBracket => Self {
                key: Key::CloseBracket,
                mods: mods | SHIFT,
            },
            _ => Self { key, mods },
        }
    }
}

pub struct Entry(pub &'static str, pub Action, pub Chord);
const fn entry(name: &'static str, action: Action, key: Key, mods: u8) -> Entry {
    Entry(name, action, Chord { key, mods })
}
pub const CUSTOM: &[Entry] = &[
    entry("Find next", Again(false), Key::G, CMD),
    entry("Find previous", Again(true), Key::G, CMD | SHIFT),
    entry("Jump to site", Jump, Key::L, CMD),
    entry("Zoom in", Zoom(1), Key::Plus, CMD),
    entry("Zoom out", Zoom(-1), Key::Minus, CMD),
    entry("Reset zoom", Zoom(0), Key::Num0, CMD),
    entry(
        "Previous document",
        Cycle(-1),
        Key::OpenBracket,
        CMD | SHIFT,
    ),
    entry("Next document", Cycle(1), Key::CloseBracket, CMD | SHIFT),
    entry("Move selected rows up", Up, Key::ArrowUp, ALT),
    entry("Move selected rows down", Down, Key::ArrowDown, ALT),
    entry("Scroll left 5 sites", Scroll(-5), Key::OpenBracket, 0),
    entry("Scroll right 5 sites", Scroll(5), Key::CloseBracket, 0),
    entry("Scroll left 50 sites", Scroll(-50), Key::Comma, SHIFT),
    entry("Scroll right 50 sites", Scroll(50), Key::Period, SHIFT),
    entry("Insert gap", Gap, Key::Minus, 0),
    entry("Insert gap in other rows", OtherGap, Key::Plus, 0),
    entry("Remove gap in other rows", OtherBack, Key::Minus, SHIFT),
    entry("Edit current sequence", Rename, Key::F2, 0),
    entry("Toggle overwrite", Typing, Key::F4, 0),
    entry("Alignment data", Organize, Key::F6, 0),
    entry("Build tree", BuildTree, Key::F7, 0),
    entry("Shortcut reference", Help, Key::F1, 0),
];
pub const FIXED: &[Entry] = &[
    entry("Open", Open, Key::O, CMD),
    entry("New from text", NewDocument, Key::N, CMD),
    entry("Save", Save, Key::S, CMD),
    entry("Save as", SaveAs, Key::S, CMD | SHIFT),
    entry("Close document", CloseTab, Key::W, CMD),
    entry("Quit", Quit, Key::Q, CMD),
    entry("Settings", Settings(Section::Appearance), Key::Comma, CMD),
    entry("Duplicate row", Duplicate, Key::D, CMD),
    entry("Reference view", Reference, Key::R, CMD),
    entry("Undo", Undo, Key::Z, CMD),
    entry("Redo", Redo, Key::Z, CMD | SHIFT),
    entry("Find", Find, Key::F, CMD),
    entry("Alignment view", View(Tab::Alignment), Key::Num1, CMD),
    entry("Tree view", View(Tab::Tree), Key::Num2, CMD),
    entry("Dot plot", View(Tab::Dot), Key::Num3, CMD),
    entry("Select all rows", SelectAll, Key::A, CMD),
    entry("Copy selection", Copy, Key::C, CMD),
    entry("Remove gap on left", Back, Key::Backspace, 0),
];
#[derive(Clone, Copy, Debug, Serialize, Deserialize, Default, PartialEq, Eq)]
pub enum Dna {
    #[default]
    Off,
    Acgt,
    Gatc,
    Tcga,
}
impl Dna {
    pub fn bases(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Acgt => "ACGT",
            Self::Gatc => "GATC",
            Self::Tcga => "TCGA",
        }
    }
    pub fn map(self, c: u8) -> u8 {
        if self == Self::Off {
            return c;
        }
        b"HJKL"
            .iter()
            .position(|&x| x == c)
            .map_or(c, |i| self.bases().as_bytes()[i])
    }
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Bindings {
    pub classic: bool,
    pub dna: Dna,
    #[serde(serialize_with = "save_overrides", deserialize_with = "load_overrides")]
    overrides: Overrides,
}
type Overrides = [Option<Chord>; CUSTOM.len()];

// Store only changed commands by name so adding or reordering entries preserves user bindings.
fn save_overrides<S: serde::Serializer>(
    slots: &Overrides,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_map(
        slots
            .iter()
            .enumerate()
            .filter_map(|(i, c)| c.map(|c| (CUSTOM[i].0, c))),
    )
}
fn load_overrides<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Overrides, D::Error> {
    let mut map = std::collections::BTreeMap::<String, Chord>::deserialize(d)?;
    Ok(std::array::from_fn(|i| map.remove(CUSTOM[i].0)))
}
impl Bindings {
    pub fn chord(&self, index: usize) -> Chord {
        self.overrides[index].unwrap_or(CUSTOM[index].2)
    }
    pub fn action(&self, key: Key, m: Modifiers) -> Option<Action> {
        if m.ctrl && (!m.command || cfg!(target_os = "macos")) {
            return None;
        }
        let chord = Chord::new(key, m);
        if let Some(i) = (0..CUSTOM.len()).find(|&i| self.chord(i) == chord) {
            return Some(CUSTOM[i].1);
        }
        let fixed = FIXED.iter().find(|e| e.2 == chord)?.1;
        if cfg!(target_os = "macos") && m.command && !matches!(fixed, SelectAll | Copy) {
            return None;
        }
        Some(fixed)
    }
}

const COMMAND: &str = if cfg!(target_os = "macos") {
    "Cmd"
} else {
    "Ctrl"
};
impl Chord {
    pub fn label(self) -> String {
        if self.mods == SHIFT {
            match self.key {
                Key::Minus => return "_".into(),
                Key::Comma => return "<".into(),
                Key::Period => return ">".into(),
                _ => (),
            }
        }
        let mut parts = vec![];
        if self.mods & CMD != 0 {
            parts.push(COMMAND)
        }
        if self.mods & ALT != 0 {
            parts.push(if cfg!(target_os = "macos") {
                "Option"
            } else {
                "Alt"
            })
        }
        if self.mods & SHIFT != 0 {
            parts.push("Shift")
        }
        parts.push(match self.key {
            Key::ArrowLeft => "Left",
            Key::ArrowRight => "Right",
            Key::ArrowUp => "Up",
            Key::ArrowDown => "Down",
            Key::Minus => "-",
            Key::Plus => "+",
            _ => self.key.symbol_or_name(),
        });
        parts.join(" + ")
    }
}
impl Bindings {
    pub fn hint(&self, action: Action) -> String {
        let action = match action {
            TreeUndo => Undo,
            TreeRedo => Redo,
            _ => action,
        };
        if let Some(i) = CUSTOM.iter().position(|e| e.1 == action) {
            return self.chord(i).label();
        }
        FIXED
            .iter()
            .find(|e| e.1 == action)
            .map(|e| e.2.label())
            .unwrap_or_default()
    }
    fn check(&self, slot: usize, chord: Chord) -> Result<(), String> {
        let key = chord.key;
        if let Some(e) = FIXED.iter().find(|e| e.2 == chord) {
            return Err(format!("{} is assigned to {}.", chord.label(), e.0));
        }
        if let Some(other) = (0..CUSTOM.len()).find(|&j| j != slot && self.chord(j) == chord) {
            return Err(format!(
                "{} is assigned to {}.",
                chord.label(),
                CUSTOM[other].0
            ));
        }
        if chord.mods > 7
            || matches!(
                key,
                Key::Escape
                    | Key::Tab
                    | Key::Enter
                    | Key::Space
                    | Key::Delete
                    | Key::Backspace
                    | Key::Copy
                    | Key::Cut
                    | Key::Paste
            )
            || (chord.mods & CMD != 0 && matches!(key, Key::V | Key::X | Key::C | Key::H | Key::M))
            || (chord.mods & (CMD | ALT) == 0
                && (matches!(
                    key,
                    Key::Home
                        | Key::End
                        | Key::PageUp
                        | Key::PageDown
                        | Key::ArrowLeft
                        | Key::ArrowRight
                        | Key::ArrowUp
                        | Key::ArrowDown
                        | Key::Questionmark
                ) || (key.name().len() == 1
                    && key.name().as_bytes()[0].is_ascii_alphanumeric())))
        {
            return Err(
                "Reserved for typing, navigation or system commands. Choose another key.".into(),
            );
        }
        Ok(())
    }
    pub fn validate(&self) -> Result<(), String> {
        for i in 0..CUSTOM.len() {
            self.check(i, self.chord(i))?
        }
        Ok(())
    }
    fn assign(&mut self, index: usize, chord: Chord) -> Result<(), String> {
        self.check(index, chord)?;
        self.overrides[index] = (chord != CUSTOM[index].2).then_some(chord);
        Ok(())
    }
    pub fn reference(&self, ctx: &Context, query: &mut String, focus: bool) -> bool {
        let mut done = false;
        let modal = Modal::new("quick-reference".into()).show(ctx, |ui| {
            ui.set_width(494.);
            ui.heading("Keyboard & Mouse");
            let search = ui.add(
                TextEdit::singleline(query)
                    .hint_text("Search commands, keys or gestures")
                    .desired_width(f32::INFINITY),
            );
            if focus {
                search.request_focus()
            }
            let q = query.to_lowercase();
            let click = format!("{COMMAND} + click");
            ui.separator();
            let mut found = false;
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height((ctx.screen_rect().height() - 200.).clamp(180., 460.))
                .show(ui, |ui| {
                    Grid::new("commands")
                        .min_col_width(229.)
                        .striped(true)
                        .spacing(vec2(12., 7.))
                        .show(ui, |ui| {
                            let mut row = |name: &str, key: &str| {
                                if !matches_query(name, key, &q) {
                                    return;
                                }
                                found = true;
                                ui.label(name);
                                ui.label(RichText::new(key).strong());
                                ui.end_row();
                            };
                            for (i, e) in CUSTOM.iter().enumerate() {
                                row(e.0, &self.chord(i).label())
                            }
                            for e in FIXED {
                                row(e.0, &e.2.label())
                            }
                            row("Paste alignment", &format!("{COMMAND} + V"));
                            row("Move cursor", "Arrows · Home · End");
                            row("Move one page", "Page Up / Page Down");
                            row("Extend column selection", "Shift + Left / Right");
                            row("Extend row selection", "Shift + Up / Down");
                            row("Cancel repeat or exit mode", "Esc");
                            row("Repeat an edit or movement", "Digits then command");
                            row("Insert gap (N with DNA keys)", "Space");
                            row("Remove a gap on the left", "Delete");
                            row("Find a site", "Type #151 in search");
                            row("Move selected rows", "Drag selected names");
                            row("Select adjacent rows", "Drag unselected names");
                            row(
                                "Toggle rows",
                                if self.classic { "Click name" } else { &click },
                            );
                            row(
                                "Select a range",
                                if self.classic {
                                    &click
                                } else {
                                    "Shift + click"
                                },
                            );
                            row("Toggle a single site", &format!("{click} ruler"));
                            row("Move rows to a new position", "Middle-click name");
                            row("Close document tab", "Middle-click tab");
                            row("Edit a row", "Double-click name");
                            row("Edit annotation", "Click track");
                            row("Select or resize sites", "Drag ruler or edge");
                            row("Add separate sites", &format!("{COMMAND} + drag ruler"));
                            row("Toggle linked branches", &format!("{click} node"));
                            row("Visit matching sites", "Click dot-plot match");
                            row("Show available actions", "Right-click");
                            row("Zoom around pointer", "Pinch");
                            if self.dna != Dna::Off {
                                row(
                                    "DNA keys in overwrite mode",
                                    &format!("H J K L  =  {}", self.dna.bases()),
                                )
                            }
                        });
                    if !found {
                        ui.weak("No matches. Try a command name or a key.");
                    }
                });
            ui.separator();
            ui.horizontal(|ui| {
                ui.weak("Customize in Settings > Keyboard & Mouse.");
                done = ui.button("Done").clicked();
            });
        });
        done || modal.should_close()
    }
}

fn matches_query(name: &str, key: &str, q: &str) -> bool {
    name.to_lowercase().contains(q) || key.to_lowercase().contains(q)
}

#[derive(Default)]
pub struct Editor {
    capture: Option<usize>,
    search: String,
    notice: Option<String>,
}
impl Editor {
    pub fn cancel(&mut self) {
        self.capture = None;
        self.notice = None
    }
    pub fn menu_action(&mut self, action: Action) {
        if self.capture.is_some()
            && let Some(entry) = FIXED.iter().find(|e| e.1 == action)
        {
            self.cancel();
            self.notice = Some(format!("{} is assigned to {}.", entry.2.label(), entry.0));
        }
    }
    pub fn capture(&mut self, ctx: &Context, bindings: &mut Bindings) -> bool {
        let Some(slot) = self.capture else {
            return false;
        };
        let event = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    repeat: false,
                    ..
                } => Some((*key, *modifiers)),
                Event::Copy => Some((Key::C, Modifiers::COMMAND)),
                Event::Paste(_) => Some((Key::V, Modifiers::COMMAND)),
                Event::Cut => Some((Key::X, Modifiers::COMMAND)),
                _ => None,
            })
        });
        if let Some((key, mods)) = event {
            self.cancel();
            if key != Key::Escape {
                self.notice = if mods.ctrl && (!mods.command || cfg!(target_os = "macos")) {
                    Some("Use Command for Mac shortcuts.".into())
                } else {
                    bindings.assign(slot, Chord::new(key, mods)).err()
                };
            }
            return true;
        }
        false
    }
    pub fn show(&mut self, ui: &mut Ui, bindings: &mut Bindings) {
        ui.horizontal(|ui| {
            ui.label("Selection");
            ui.selectable_value(&mut bindings.classic, false, "Standard");
            ui.selectable_value(&mut bindings.classic, true, "Classic SeaView");
            if ui.small_button("Reset shortcuts").clicked() {
                *bindings = Default::default();
                self.cancel()
            }
        });
        ui.weak(if bindings.classic {
            format!("Click to toggle rows. {COMMAND}-click extends a range. Shift-click selects one row.")
        } else {
            format!("Shift-click selects a range. {COMMAND}-click toggles individual rows.")
        });
        ui.horizontal(|ui| {
            ui.label("DNA keys   H J K L");
            for layout in [Dna::Off, Dna::Gatc, Dna::Tcga, Dna::Acgt] {
                ui.selectable_value(&mut bindings.dna, layout, layout.bases());
            }
        });
        ui.weak("In DNA overwrite mode these keys enter bases and Space enters N.");
        ui.separator();
        let filter = ui.add(
            TextEdit::singleline(&mut self.search)
                .hint_text("Filter shortcuts")
                .desired_width(f32::INFINITY),
        );
        if filter.has_focus() {
            self.capture = None
        }
        let q = self.search.to_lowercase();
        Grid::new("change-shortcuts")
            .spacing(vec2(10., 5.))
            .striped(true)
            .show(ui, |ui| {
                for (i, e) in CUSTOM.iter().enumerate() {
                    let key = bindings.chord(i).label();
                    if !matches_query(e.0, &key, &q) {
                        continue;
                    }
                    ui.label(e.0);
                    let active = self.capture == Some(i);
                    let button =
                        Button::new(if active { "Press keys…" } else { &key }).selected(active);
                    if ui
                        .add_sized([156., 23.], button)
                        .on_hover_text("Click, then press a shortcut. Esc cancels.")
                        .clicked()
                    {
                        filter.surrender_focus();
                        self.notice = None;
                        self.capture = (!active).then_some(i)
                    }
                    if bindings.overrides[i].is_some() && ui.small_button("Reset").clicked() {
                        self.cancel();
                        self.notice = bindings.assign(i, e.2).err();
                    }
                    ui.end_row();
                }
            });
        ui.separator();
        ui.weak("Standard application shortcuts are fixed.");
        for e in FIXED {
            let key = e.2.label();
            if matches_query(e.0, &key, &q) {
                ui.horizontal(|ui| {
                    ui.label(e.0);
                    ui.weak(key);
                });
            }
        }
    }
    pub fn notice(&self, ui: &mut Ui) {
        if let Some(i) = self.capture {
            ui.label(format!("Press keys for {} or Esc to cancel.", CUSTOM[i].0));
        } else if let Some(msg) = &self.notice {
            ui.colored_label(ui.visuals().error_fg_color, msg);
        } else {
            ui.weak("Click a shortcut to change it. Esc cancels.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_changes_round_trip_and_reset() {
        let mut keys = Bindings::default();
        keys.validate().unwrap();
        let slot = CUSTOM.iter().position(|e| e.1 == Again(false)).unwrap();
        let shortcut = Chord::new(Key::K, Modifiers::COMMAND);
        keys.assign(slot, shortcut).unwrap();
        let encoded = serde_json::to_string(&keys).unwrap();
        let mut loaded: Bindings = serde_json::from_str(&encoded).unwrap();
        loaded.validate().unwrap();
        assert_eq!(loaded, keys);
        assert!(loaded.action(Key::G, Modifiers::COMMAND).is_none());
        assert!(matches!(
            loaded.action(Key::K, Modifiers::COMMAND),
            Some(Again(false))
        ));
        assert_eq!(loaded.hint(Again(false)), shortcut.label());
        loaded.assign(slot, CUSTOM[slot].2).unwrap();
        assert_eq!(loaded, Bindings::default());
    }

    #[test]
    fn reject_duplicate_reserved_and_equivalent_shortcuts() {
        let mut keys = Bindings::default();
        let cmd = Modifiers::COMMAND;
        for (key, m) in [
            (Key::L, cmd),
            (Key::S, cmd),
            (Key::V, cmd),
            (Key::X, cmd),
            (Key::C, cmd | Modifiers::SHIFT),
            (Key::A, Modifiers::NONE),
            (Key::Num7, Modifiers::SHIFT),
            (Key::ArrowRight, Modifiers::SHIFT),
            (Key::Equals, cmd),
            (Key::CloseCurlyBracket, cmd),
        ] {
            assert!(keys.assign(0, Chord::new(key, m)).is_err(), "{key:?}");
        }
        assert_eq!(keys, Bindings::default());
        assert!(matches!(
            keys.action(Key::Equals, cmd | Modifiers::SHIFT),
            Some(Zoom(1))
        ));
        assert!(matches!(
            keys.action(Key::OpenCurlyBracket, cmd),
            Some(Cycle(-1))
        ));
    }
}
