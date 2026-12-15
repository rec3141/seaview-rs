use crate::app::{Action, App};
use eframe::egui::*;
use seaview::{
    Result,
    metadata::{positions, ranges},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Sites,
    Group,
    Track,
    Header,
}
#[derive(Default)]
pub struct Editor {
    kind: Option<Kind>,
    name: String,
    text: String,
    error: String,
}
impl Editor {
    pub fn track(name: &str, text: &str) -> Self {
        Self {
            kind: Some(Kind::Track),
            name: name.into(),
            text: text.into(),
            error: String::new(),
        }
    }
    pub fn new(a: &App) -> Self {
        Self {
            kind: Some(Kind::Sites),
            text: ranges(&a.marked()),
            ..Default::default()
        }
    }
}
pub fn show(ctx: &Context, a: &mut App, editor: &mut Editor) -> bool {
    use Kind::*;
    let mut done = false;
    let mut save = false;
    let mut delete = false;
    let mut kind = editor.kind.unwrap_or(Sites);
    let response = Modal::new("organize".into()).show(ctx, |ui| {
        ui.set_width(475.);
        ui.heading("Alignment data");
        ui.horizontal(|ui| {
            for (key, title) in [
                (Sites, "Site sets"),
                (Group, "Species groups"),
                (Track, "Annotations"),
                (Header, "Header"),
            ] {
                if ui.selectable_value(&mut kind, key, title).changed() {
                    editor.kind = Some(key);
                    editor.name.clear();
                    editor.error.clear();
                    editor.text = match key {
                        Group => {
                            let mut v = a.selection.clone();
                            v.sort_unstable();
                            ranges(&v)
                        }
                        Sites => ranges(&a.marked()),
                        Track => String::new(),
                        Header => a.a.meta.header.clone(),
                    };
                }
            }
        });
        let m = &a.a.meta;
        if kind != Header {
            let names: Vec<_> = match kind {
                Sites => m.sites.keys().collect(),
                Group => m.groups.keys().collect(),
                _ => m.tracks.keys().collect(),
            };
            ScrollArea::vertical().max_height(108.).show(ui, |ui| {
                for name in names {
                    ui.horizontal(|ui| {
                        if ui.selectable_label(name == &editor.name, name).clicked() {
                            editor.name = name.clone();
                            editor.text = match kind {
                                Sites => ranges(&m.sites[name]),
                                Group => ranges(&m.groups[name]),
                                _ => m.tracks[name].clone(),
                            };
                        }
                        let (members, limit) = match kind {
                            Sites => (&m.sites[name], a.sites.len()),
                            Group => (&m.groups[name], a.a.rows.len()),
                            _ => return,
                        };
                        let first = members.first().copied().filter(|&i| i < limit);
                        if ui
                            .add_enabled(first.is_some(), Button::new("Select").small())
                            .clicked()
                            && let Some(first) = first
                        {
                            let valid =
                                members.iter().copied().take_while(|&i| i < limit).collect();
                            if kind == Sites {
                                a.range = None;
                                a.input.column_anchor = None;
                                a.mask = valid;
                                a.col = first;
                            } else {
                                a.selection = valid;
                                a.row = first;
                                a.anchor = first;
                            }
                            a.reveal = true;
                            done = true
                        }
                    });
                }
            });
            ui.separator();
            ui.add(
                TextEdit::singleline(&mut editor.name)
                    .hint_text("Name")
                    .desired_width(f32::INFINITY),
            );
        }
        if kind == Sites {
            ui.horizontal(|ui| {
                if ui.small_button("Marked sites").clicked() {
                    editor.text = ranges(&a.marked())
                }
                if ui.small_button("Variable").clicked() {
                    editor.text = ranges(
                        &a.sites
                            .iter()
                            .enumerate()
                            .filter_map(|(i, s)| s.variable.then_some(i))
                            .collect::<Vec<_>>(),
                    )
                }
                for frame in 1..=3 {
                    if ui.small_button(format!("Codon {frame}")).clicked() {
                        editor.text = format!("{frame}-.\\3")
                    }
                }
            });
        }
        ui.label(match kind {
            Sites => "Sites counted from 1, e.g. 1-5 9 13-20",
            Group => "Row numbers counted from 1, e.g. 1 3-6",
            Track => "One character per site. Spaces leave sites blank.",
            Header => "Document notes",
        });
        ScrollArea::vertical()
            .max_height(128.)
            .id_salt("values")
            .show(ui, |ui| {
                ui.add(
                    TextEdit::multiline(&mut editor.text)
                        .code_editor()
                        .desired_width(f32::INFINITY)
                        .desired_rows(3),
                );
            });
        if !editor.error.is_empty() {
            ui.colored_label(Color32::LIGHT_RED, &editor.error);
        }
        ui.horizontal(|ui| {
            save = ui.button("Save changes").clicked();
            delete = ui.button("Delete").clicked();
            done |= ui.button("Close").clicked();
        });
    });
    if save || delete {
        let key = editor.name.trim().to_string();
        let text = &editor.text;
        let res = a.change(|s| -> Result<()> {
            if kind != Header && key.is_empty() {
                return Err("Choose a name".into());
            }
            let m = &mut s.a.meta;
            match kind {
                Sites | Group => {
                    let (sets, n) = if kind == Sites {
                        (&mut m.sites, s.sites.len())
                    } else {
                        (&mut m.groups, s.a.rows.len())
                    };
                    if delete {
                        sets.remove(&key);
                    } else {
                        sets.insert(key, positions(text, n)?);
                    }
                }
                Track => {
                    if delete {
                        m.tracks.remove(&key);
                    } else {
                        if !text.is_ascii()
                            || text.contains(['\n', '\r'])
                            || text.len() > s.sites.len()
                        {
                            return Err(format!(
                                "Use one line of up to {} ASCII characters",
                                s.sites.len()
                            ));
                        }
                        m.tracks.insert(key, text.clone());
                    }
                }
                Header => m.header = if delete { String::new() } else { text.clone() },
            }
            Ok(())
        });
        match res {
            Ok(()) => done = true,
            Err(e) => editor.error = e,
        }
    }
    done || response.should_close()
}

pub fn commands(ui: &mut Ui, a: &mut App) {
    for (title, act) in [
        ("Reverse", Action::Reverse),
        ("Complement", Action::Complement),
        ("Reverse complement", Action::ReverseComplement),
        ("U → T", Action::ToDna),
        ("T → U", Action::ToRna),
        ("Remove gaps", Action::Ungap),
    ] {
        if (matches!(act, Action::Reverse | Action::Ungap) || !a.a.protein)
            && ui.button(title).clicked()
        {
            a.next = Some(act);
            ui.close()
        }
    }
}
pub fn transform(a: &mut App, action: Action) -> Result<()> {
    use Action::*;
    for &i in &a.selection {
        let row = &mut a.a.rows[i];
        if matches!(action, Ungap) {
            row.seq.retain(|&c| c != b'-');
            if row.seq.is_empty() {
                return Err("A row contains only gaps".into());
            }
            continue;
        }
        if matches!(action, Reverse | ReverseComplement) {
            row.seq.reverse()
        }
        let rna = row.seq.iter().any(|c| c.eq_ignore_ascii_case(&b'U'));
        for c in &mut row.seq {
            let b = c.to_ascii_uppercase();
            let base = match action {
                Complement | ReverseComplement => match b {
                    b'A' if rna => b'U',
                    _ => b"ACGTURYKMBDHV"
                        .iter()
                        .position(|&x| x == b)
                        .map_or(b, |i| b"TGCAAYRMKVHDB"[i]),
                },
                ToDna if b == b'U' => b'T',
                ToRna if b == b'T' => b'U',
                _ => b,
            };
            *c = if c.is_ascii_lowercase() {
                base.to_ascii_lowercase()
            } else {
                base
            };
        }
    }
    Ok(())
}
