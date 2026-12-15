use crate::app::{Action, App, Colors, Tab};
use crate::settings::{self, Section};
use Action::*;
use eframe::egui::*;
use seaview::align::Tool;

pub struct Palette {
    pub bg: Color32,
    pub surface: Color32,
    pub line: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub blue: Color32,
    pub highlight: Color32,
    pub dark: bool,
}
pub fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}
pub fn palette(dark: bool) -> Palette {
    let choose = |a, b| rgb(if dark { b } else { a });
    Palette {
        bg: choose(0xf5f7fa, 0x202329),
        surface: choose(0xffffff, 0x181b20),
        line: choose(0xdfe4ec, 0x343a44),
        text: choose(0x192b43, 0xe8edf6),
        muted: choose(0x64748b, 0xa4b2c6),
        blue: choose(0x106cea, 0x56a5ff),
        highlight: choose(0xe0edff, 0x203e61),
        dark,
    }
}

pub fn setup(ctx: &Context) {
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    ctx.set_theme(ThemePreference::System);
    for theme in [Theme::Light, Theme::Dark] {
        let p = palette(theme == Theme::Dark);
        let mut style = Style::default();
        let mut v = if p.dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        v.panel_fill = p.bg;
        v.window_fill = p.surface;
        v.extreme_bg_color = p.surface;
        v.override_text_color = Some(p.text);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.line);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
        v.widgets.inactive.weak_bg_fill = p.surface;
        v.widgets.inactive.bg_fill = p.surface;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.line);
        v.widgets.hovered.weak_bg_fill = p.highlight;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.blue);
        v.widgets.active.weak_bg_fill = p.highlight;
        v.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.blue);
        v.selection.bg_fill = p.highlight;
        v.selection.stroke = Stroke::new(1.0_f32, p.blue);
        v.widgets.inactive.corner_radius = 6.into();
        v.widgets.hovered.corner_radius = 6.into();
        v.widgets.active.corner_radius = 6.into();
        v.window_corner_radius = 12.into();
        style.visuals = v;
        style.spacing.button_padding = vec2(10., 5.);
        style.spacing.interact_size.y = 27.;
        style.spacing.item_spacing = vec2(7., 6.);
        style
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(14.));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::proportional(14.));
        ctx.set_style_of(theme, style);
    }
    #[cfg(target_os = "macos")]
    {
        let mut fonts = FontDefinitions::default();
        for (file, family) in [
            ("SFNS.ttf", FontFamily::Proportional),
            ("SFNSMono.ttf", FontFamily::Monospace),
        ] {
            if let Ok(data) = std::fs::read(format!("/System/Library/Fonts/{file}")) {
                fonts
                    .font_data
                    .insert(file.into(), FontData::from_owned(data).into());
                fonts
                    .families
                    .get_mut(&family)
                    .unwrap()
                    .insert(0, file.into());
            }
        }
        ctx.set_fonts(fonts);
    }
}

fn icon(ui: &Ui, center: Pos2, kind: &str, color: Color32) {
    let path = |points: &[(f32, f32)]| {
        ui.painter().add(Shape::line(
            points.iter().map(|&(x, y)| center + vec2(x, y)).collect(),
            Stroke::new(1.55_f32, color),
        ));
    };
    match kind {
        "open" => {
            path(&[
                (-8., 5.),
                (-8., -6.),
                (-2., -6.),
                (0., -4.),
                (7., -4.),
                (7., -1.),
            ]);
            path(&[(-8., 6.), (-6., -1.), (9., -1.), (7., 6.), (-8., 6.)]);
        }
        "save" => {
            path(&[(0., -8.), (0., 3.)]);
            path(&[(-4., -1.), (0., 3.), (4., -1.)]);
            path(&[(-7., 2.), (-7., 7.), (7., 7.), (7., 2.)]);
        }
        "undo" | "redo" => {
            let s = if kind == "undo" { 1. } else { -1. };
            path(&[(-2. * s, -7.), (-7. * s, -2.), (-2. * s, 3.)]);
            path(&[
                (-7. * s, -2.),
                (2. * s, -2.),
                (5. * s, -1.),
                (7. * s, 2.),
                (7. * s, 6.),
            ]);
        }
        "side" => {
            path(&[(-8., -6.), (8., -6.), (8., 6.), (-8., 6.), (-8., -6.)]);
            path(&[(2., -6.), (2., 6.)]);
        }
        "tree" => {
            path(&[(-8., 0.), (-4., 0.), (-4., -5.), (6., -5.)]);
            path(&[(-4., 0.), (-4., 5.), (6., 5.)]);
            path(&[(1., 5.), (1., 0.), (6., 0.)]);
        }
        "grid" => {
            for y in [-5., 0., 5.] {
                path(&[(-7., y), (-4., y)]);
                path(&[(-2., y), (7., y)]);
            }
        }
        "dots" => {
            for (x, y) in [
                (-6., 5.),
                (-2., 1.),
                (2., -3.),
                (6., -7.),
                (-6., -3.),
                (2., 5.),
                (6., 1.),
            ] {
                ui.painter().circle_filled(center + vec2(x, y), 1.45, color);
            }
        }
        "search" => {
            ui.painter()
                .circle_stroke(center - vec2(1.5, 1.5), 5., Stroke::new(1.5_f32, color));
            path(&[(2., 2.), (7., 7.)]);
        }
        _ => (),
    }
}
fn button(ui: &mut Ui, p: &Palette, kind: &str, label: &str, w: f32, on: bool) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(w, 29.), Sense::click());
    let color = if on { p.blue } else { p.text };
    ui.painter().rect(
        rect,
        7,
        if r.hovered() || on {
            p.highlight
        } else {
            p.surface
        },
        Stroke::new(1.0_f32, p.line),
        StrokeKind::Inside,
    );
    icon(
        ui,
        pos2(
            if label.is_empty() {
                rect.center().x
            } else {
                rect.left() + 17.
            },
            rect.center().y,
        ),
        kind,
        color,
    );
    if !label.is_empty() {
        ui.painter().text(
            rect.left_center() + vec2(33., 0.),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(14.),
            color,
        );
    }
    r.on_hover_cursor(CursorIcon::PointingHand)
}
pub(crate) fn option(ui: &mut Ui, a: &mut App, text: &str, act: Action) {
    let hint = a.prefs.keys.hint(act);
    let mut button = Button::new(text);
    if !hint.is_empty() {
        button = button.shortcut_text(hint)
    }
    if ui.add(button).clicked() {
        a.next = Some(act);
        ui.close();
    }
}
fn dropdown(ui: &mut Ui, title: &str, content: impl FnOnce(&mut Ui)) {
    let menu = ui.menu_button(format!("{title}    "), content);
    let center = menu.response.rect.right_center() - vec2(12., 0.);
    let color = ui.visuals().text_color();
    ui.painter().add(Shape::line(
        vec![
            center + vec2(-3.5, -2.),
            center + vec2(0., 2.),
            center + vec2(3.5, -2.),
        ],
        Stroke::new(1.4_f32, color),
    ));
}
fn header(ui: &mut Ui, a: &mut App, p: &Palette) {
    ui.horizontal_centered(|ui| {
        ui.add(Image::new(&a.logo).fit_to_exact_size(vec2(41., 41.)));
        let available = ui.available_width();
        let (doc, doc_hover) = ui.allocate_exact_size(
            vec2((available * 0.5 - 205.).max(128.), 42.),
            Sense::hover(),
        );
        doc_hover.on_hover_text(&a.name);
        let draw = ui.painter().with_clip_rect(doc);
        draw.text(
            doc.left_top() + vec2(0., 3.),
            Align2::LEFT_TOP,
            format!(
                "{}{}",
                a.name,
                if a.dirty || a.tree_dirty { "  •" } else { "" }
            ),
            FontId::proportional(17.),
            p.text,
        );
        let sub = if !a.standalone && available < 900. {
            format!("{} rows   ·   {} sites", a.a.rows.len(), a.sites.len())
        } else if a.standalone {
            format!("{} tips", a.tree.as_ref().unwrap().leaves())
        } else {
            format!(
                "{}   ·   {} sequences   ·   {} sites",
                if a.a.protein { "Protein" } else { "DNA / RNA" },
                a.a.rows.len(),
                a.sites.len()
            )
        };
        draw.text(
            doc.left_bottom() - vec2(0., 2.),
            Align2::LEFT_BOTTOM,
            sub,
            FontId::proportional(12.),
            p.muted,
        );
        if !a.standalone {
            let (rect, _) = ui.allocate_exact_size(vec2(310., 35.), Sense::hover());
            ui.painter()
                .rect_filled(rect, 9, if p.dark { rgb(0x11151a) } else { rgb(0xe5eaf1) });
            let mut x = rect.left() + 3.;
            for (tab, title, key, w) in [
                (Tab::Alignment, "Alignment", "grid", 120.),
                (Tab::Tree, "Tree", "tree", 83.),
                (Tab::Dot, "Dot plot", "dots", 101.),
            ] {
                let cell = Rect::from_min_size(pos2(x, rect.top() + 3.), vec2(w, 29.));
                let r = ui
                    .interact(cell, ui.id().with(key), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                if r.clicked() {
                    a.next = Some(View(tab));
                }
                let selected = a.tab == tab;
                let c = if selected { p.blue } else { p.muted };
                if selected || r.hovered() {
                    ui.painter()
                        .rect_filled(cell, 7, if selected { p.surface } else { p.bg });
                }
                icon(ui, cell.left_center() + vec2(20., 0.), key, c);
                ui.painter().text(
                    cell.left_center() + vec2(36., 0.),
                    Align2::LEFT_CENTER,
                    title,
                    FontId::proportional(14.),
                    if selected { p.text } else { c },
                );
                x += w;
            }
        }
        ui.with_layout(Layout::right_to_left(eframe::egui::Align::Center), |ui| {
            if button(ui, p, "save", "Save As…", 103., false).clicked() {
                a.next = Some(SaveAs);
            }
            if button(ui, p, "open", "Open", 79., false)
                .on_hover_text("Open any alignment or tree")
                .clicked()
            {
                a.next = Some(Open);
            }
            ui.menu_button("•••", |ui| {
                option(ui, a, "New from text…", NewDocument);
                option(ui, a, "Save", Save);
                option(ui, a, "Close document", CloseTab);
                option(ui, a, "Load example", Example);
                option(ui, a, "Settings…", Settings(Section::Appearance));
                option(ui, a, "Keyboard & Mouse…", Settings(Section::Keyboard));
                option(ui, a, "Helper Apps…", Helpers);
                option(ui, a, "Shortcut reference", Help);
                ui.menu_button("Navigation", |ui| {
                    option(ui, a, "Find", Find);
                    option(ui, a, "Find next", Again(false));
                    option(ui, a, "Find previous", Again(true));
                    option(ui, a, "Jump to site", Jump);
                    ui.separator();
                    option(ui, a, "Previous document", Cycle(-1));
                    option(ui, a, "Next document", Cycle(1));
                    ui.separator();
                    option(ui, a, "Zoom in", Zoom(1));
                    option(ui, a, "Zoom out", Zoom(-1));
                    option(ui, a, "Reset zoom", Zoom(0));
                });
                ui.separator();
                let old = a.prefs.theme;
                settings::themes(ui, &mut a.prefs.theme);
                if old != a.prefs.theme {
                    a.prefs.theme.apply(ui.ctx());
                }
            });
        });
    });
}

fn linked_trees(ui: &mut Ui, a: &mut App) {
    option(ui, a, "Link Newick file…", LoadTree(None));
    for i in 0..a.a.meta.trees.len() {
        let label = format!("Show {}", a.a.meta.trees[i].0);
        option(ui, a, &label, LoadTree(Some(i)));
    }
}

fn tools(ui: &mut Ui, a: &mut App, p: &Palette) {
    ui.horizontal_centered(|ui| match a.tab {
        Tab::Tree => {
            use crate::plots::Tool;
            ui.selectable_value(&mut a.view.circular, false, "Rectangular");
            ui.selectable_value(&mut a.view.circular, true, "Circular");
            ui.separator();
            ui.checkbox(&mut a.prefs.scaled, "Lengths");
            ComboBox::from_id_salt("tree_tool")
                .selected_text(a.view.tool.name())
                .show_ui(ui, |ui| {
                    for tool in [Tool::Rotate, Tool::Reroot, Tool::Select, Tool::Focus] {
                        if !a.standalone || tool != Tool::Select {
                            ui.selectable_value(&mut a.view.tool, tool, tool.name());
                        }
                    }
                });
            if !a.view.focus.is_empty() && ui.button("Full tree").clicked() {
                a.view.focus.clear()
            }
            if !a.standalone && ui.button("Build…").clicked() {
                a.next = Some(BuildTree)
            }
            dropdown(ui, "Tree", |ui| {
                ui.checkbox(&mut a.view.hide_support, "Hide internal labels");
                option(ui, a, "Reverse root", Flip);
                if !a.view.undo.is_empty() {
                    option(ui, a, "Undo tree edit", TreeUndo)
                }
                if !a.view.redo.is_empty() {
                    option(ui, a, "Redo tree edit", TreeRedo)
                }
                if !a.standalone {
                    option(ui, a, "Reorder rows by tree", Reorder);
                    option(ui, a, "Store tree in alignment", Embed);
                    linked_trees(ui, a);
                }
                ui.separator();
                option(ui, a, "Export SVG…", Graphic(false));
                option(ui, a, "Export PDF…", Graphic(true));
            });
            ui.with_layout(Layout::right_to_left(eframe::egui::Align::Center), |ui| {
                zoom(ui, &mut a.tree_zoom, 2.);
            });
        }
        Tab::Dot => {
            for i in 0..2 {
                ui.label(if i == 0 { "X" } else { "Y" });
                ComboBox::from_id_salt(i)
                    .width(205.)
                    .selected_text(&a.a.rows[a.pair[i]].name)
                    .show_ui(ui, |ui| {
                        for (j, r) in a.a.rows.iter().enumerate() {
                            ui.selectable_value(&mut a.pair[i], j, &r.name);
                        }
                    });
            }
            ui.label("Exact match length");
            ui.add(DragValue::new(&mut a.prefs.word).range(1..=50));
            if ui.available_width() > 138. {
                ui.with_layout(Layout::right_to_left(eframe::egui::Align::Center), |ui| {
                    zoom(ui, &mut a.input.dot_zoom, 5.);
                });
            }
        }
        Tab::Alignment => {
            for (enabled, key, action, title) in [
                (
                    a.reference.is_none() && a.nucleotide.is_none() && a.can_undo(),
                    "undo",
                    Undo,
                    "Undo",
                ),
                (
                    a.reference.is_none() && a.nucleotide.is_none() && a.can_redo(),
                    "redo",
                    Redo,
                    "Redo",
                ),
            ] {
                ui.add_enabled_ui(enabled, |ui| {
                    if button(ui, p, key, "", 32., false)
                        .on_hover_text(title)
                        .clicked()
                    {
                        a.next = Some(action);
                    }
                });
            }
            dropdown(ui, if a.overwrite { "Typing on" } else { "Edit" }, |ui| {
                option(ui, a, "Select all rows", SelectAll);
                option(ui, a, "Copy selected as FASTA", Copy);
                option(ui, a, "Save selected…", ExportSelection);
                ui.separator();
                option(ui, a, "Build tree…", BuildTree);
                ui.menu_button("Associated trees", |ui| linked_trees(ui, a));
                ui.menu_button("Statistics", |ui| {
                    option(ui, a, "All rows", Stats(false));
                    option(ui, a, "Selection", Stats(true));
                });
                if a.nucleotide.is_some() {
                    option(ui, a, "Return to nucleotides", Protein(0));
                    return;
                }
                if a.reference.is_some() {
                    option(ui, a, "Exit reference view", Reference);
                    return;
                }
                option(
                    ui,
                    a,
                    if a.overwrite {
                        "Stop overwriting residues"
                    } else {
                        "Type to overwrite residues"
                    },
                    Typing,
                );
                ui.menu_button("Gaps and columns", |ui| {
                    option(ui, a, "Insert gap", Gap);
                    option(ui, a, "Remove gap on left", Back);
                    option(ui, a, "Insert gap in other rows", OtherGap);
                    option(ui, a, "Remove gap in other rows", OtherBack);
                    option(ui, a, "Remove all-gap columns", Trim);
                    if a.range.is_some() || !a.mask.is_empty() {
                        option(ui, a, "Delete marked columns", DeleteRange);
                    }
                });
                ui.separator();
                ui.menu_button("Sequences", |ui| {
                    option(ui, a, "Add sequence…", Add);
                    option(ui, a, "Append from text…", Append);
                    option(ui, a, "Edit current sequence…", Rename);
                    option(ui, a, "Duplicate current sequence", Duplicate);
                    ui.separator();
                    option(ui, a, "Delete selected rows", Delete);
                });
                ui.menu_button("Transform selected rows", |ui| {
                    crate::organize::commands(ui, a)
                });
                ui.menu_button("Move selected rows", |ui| {
                    option(ui, a, "Move up", Up);
                    option(ui, a, "Move down", Down);
                });
                ui.separator();
                ui.menu_button("Consensus", |ui| {
                    let label = format!("Add consensus ({}%)", a.prefs.consensus.threshold);
                    option(ui, a, &label, AddConsensus);
                    option(ui, a, "Consensus options…", Settings(Section::Consensus));
                });
                option(
                    ui,
                    a,
                    if a.a.protein {
                        "Treat as nucleotides"
                    } else {
                        "Treat as protein"
                    },
                    ToggleKind,
                );
                if !a.a.protein {
                    ui.menu_button("View as protein", |ui| {
                        for i in 0..3 {
                            option(ui, a, &format!("Frame {}", i + 1), Protein(i))
                        }
                    });
                }
            });
            if a.nucleotide.is_some() {
                if ui.button("Back to DNA / RNA").clicked() {
                    a.next = Some(Protein(0))
                }
            } else {
                ui.add_enabled_ui(a.reference.is_none(), |ui| {
                    if ui.button("Data…").clicked() {
                        a.next = Some(Organize)
                    }
                    dropdown(ui, "Align", |ui| {
                        let preferred = a.prefs.aligner;
                        option(
                            ui,
                            a,
                            &format!("Align all with {}", preferred.label()),
                            Action::Align(preferred),
                        );
                        ui.separator();
                        for t in Tool::ALL {
                            if t != preferred {
                                option(ui, a, t.label(), Action::Align(t));
                            }
                        }
                        ui.separator();
                        option(
                            ui,
                            a,
                            "Align selected rows in marked sites or full width",
                            Region(true, false),
                        );
                        if a.range.is_some() || !a.mask.is_empty() {
                            option(
                                ui,
                                a,
                                "Align all rows in marked sites",
                                Region(false, false),
                            )
                        }
                        option(
                            ui,
                            a,
                            "Align selected profile against remaining rows",
                            Region(true, true),
                        );
                        option(ui, a, "Concatenate by name…", Concatenate);
                        ui.separator();
                        option(ui, a, "Build tree…", BuildTree);
                        option(ui, a, "Helper Apps…", Helpers);
                        option(ui, a, "Files & tools…", Settings(Section::Files));
                    });
                });
            }
            ui.separator();
            let mode = if a.reference.is_some() {
                "By reference"
            } else {
                match a.prefs.colors {
                    Colors::Codon => "By codon",
                    Colors::Hydropathy => "Hydropathy",
                    Colors::Residue
                        if a.prefs.scheme != crate::residues::Scheme::Modern
                            && (!a.a.protein
                                || a.prefs.scheme == crate::residues::Scheme::Classic) =>
                    {
                        a.prefs.scheme.short()
                    }
                    Colors::Residue => "By residue",
                    Colors::Differences => "Differences",
                    Colors::Plain => "Plain text",
                }
            };
            ComboBox::from_id_salt("color")
                .height(460.)
                .width(126.)
                .selected_text(mode)
                .show_ui(ui, |ui| {
                    for (color, title) in [
                        (Colors::Residue, "By residue"),
                        (Colors::Differences, "Differences from consensus"),
                        (Colors::Plain, "Plain text"),
                        (Colors::Codon, "Codons by amino acid"),
                        (Colors::Hydropathy, "Protein hydropathy"),
                    ] {
                        if ui
                            .selectable_label(
                                a.reference.is_none() && a.prefs.colors == color,
                                title,
                            )
                            .clicked()
                        {
                            a.prefs.colors = color;
                            if a.reference.is_some() {
                                a.next = Some(Reference);
                            }
                        }
                    }
                    option(
                        ui,
                        a,
                        if a.reference.is_some() {
                            "Exit reference view"
                        } else {
                            "Use selected row as reference"
                        },
                        Reference,
                    );
                    ui.separator();
                    ui.weak("Residue palette");
                    for scheme in crate::residues::Scheme::ALL {
                        use crate::residues::Scheme;
                        if a.a.protein && !matches!(scheme, Scheme::Modern | Scheme::Classic) {
                            continue;
                        }
                        if ui
                            .selectable_value(&mut a.prefs.scheme, scheme, scheme.label())
                            .on_hover_text(scheme.description())
                            .clicked()
                        {
                            a.prefs.colors = Colors::Residue;
                            if a.reference.is_some() {
                                a.next = Some(Reference);
                            }
                        }
                    }
                    ui.separator();
                    option(ui, a, "Display settings…", Settings(Section::Appearance));
                });
            ui.with_layout(Layout::right_to_left(eframe::egui::Align::Center), |ui| {
                if button(ui, p, "side", "", 34., a.prefs.side)
                    .on_hover_text("Sequence inspector")
                    .clicked()
                {
                    a.prefs.side = !a.prefs.side;
                }
                zoom(ui, &mut a.prefs.zoom, 2.);
                ui.separator();
                let r = ui.add(
                    TextEdit::singleline(&mut a.query)
                        .desired_width((ui.available_width() - 45.).clamp(120., 220.))
                        .hint_text("Name, motif or #site")
                        .margin(Margin::symmetric(9, 6)),
                );
                r.context_menu(|ui| {
                    option(ui, a, "Find next", Again(false));
                    option(ui, a, "Find previous", Again(true));
                    option(ui, a, "Jump to site", Jump);
                });
                if a.focus_search {
                    r.request_focus();
                    if let Some(mut state) = TextEdit::load_state(ui.ctx(), r.id) {
                        let cursor = eframe::egui::text::CCursor::new(a.query.chars().count());
                        state
                            .cursor
                            .set_char_range(Some(eframe::egui::text::CCursorRange::one(cursor)));
                        state.store(ui.ctx(), r.id);
                    }
                    a.focus_search = false;
                }
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    a.search_direction(ui.input(|i| i.modifiers.shift));
                    r.request_focus();
                }
                if button(ui, p, "search", "", 32., false)
                    .on_hover_text("Find next")
                    .clicked()
                {
                    a.search();
                }
            });
        }
    });
}
fn zoom(ui: &mut Ui, z: &mut f32, max: f32) {
    if ui.button("+").clicked() {
        *z = (*z + 0.1).min(max);
    }
    if ui
        .add_sized(
            [48., 25.],
            Button::new(format!("{:.0}%", *z * 100.)).frame(false),
        )
        .on_hover_text("Reset zoom")
        .clicked()
    {
        *z = 1.;
    }
    if ui.button("−").clicked() {
        *z = (*z - 0.1).max(0.6);
    }
}

fn inspector(ui: &mut Ui, a: &mut App, p: &Palette) {
    let row = &a.a.rows[a.row];
    let editable = a.reference.is_none() && a.nucleotide.is_none() && !a.busy();
    let total = a.sites.len();
    let gaps = row.gaps(total);
    let line = |ui: &mut Ui, name: &str, value: String| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(name).color(p.muted));
            ui.with_layout(Layout::right_to_left(eframe::egui::Align::Center), |ui| {
                ui.label(value);
            });
        });
    };
    ui.spacing_mut().item_spacing.y = 9.;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Sequence").size(16.).strong());
        ui.with_layout(Layout::right_to_left(eframe::egui::Align::Center), |ui| {
            if editable && ui.small_button("Edit").clicked() {
                a.next = Some(Rename);
            }
        });
    });
    ui.label(RichText::new(&row.name).size(16.).color(p.blue));
    line(ui, "Ungapped length", (total - gaps).to_string());
    line(
        ui,
        "Gaps",
        format!("{:.1}%", 100. * gaps as f32 / total.max(1) as f32),
    );
    if !a.a.protein {
        let count = |b| {
            row.seq
                .iter()
                .filter(|c| c.to_ascii_uppercase() == b)
                .count()
        };
        let gc = count(b'G') + count(b'C');
        let known = gc + count(b'A') + count(b'T') + count(b'U');
        line(
            ui,
            "GC content",
            if known == 0 {
                "—".into()
            } else {
                format!("{:.1}%", 100. * gc as f32 / known as f32)
            },
        );
        ui.add_space(3.);
        for (b, label) in [(b'A', "A"), (b'C', "C"), (b'G', "G"), (b'T', "T/U")] {
            let v = count(b) + if b == b'T' { count(b'U') } else { 0 };
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 15.), Sense::hover());
            let bar = Rect::from_min_max(
                r.left_center() + vec2(30., -4.),
                r.right_center() - vec2(38., -4.),
            );
            let c = crate::residues::inspector(b, p, &a.prefs);
            ui.painter().text(
                r.left_center(),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(13.),
                c,
            );
            ui.painter().rect_filled(bar, 4, p.line);
            ui.painter().rect_filled(
                Rect::from_min_size(
                    bar.min,
                    vec2(bar.width() * v as f32 / known.max(1) as f32, 8.),
                ),
                4,
                c,
            );
            ui.painter().text(
                r.right_center(),
                Align2::RIGHT_CENTER,
                v.to_string(),
                FontId::proportional(13.),
                p.text,
            );
        }
    }
    ui.add_space(5.);
    ui.separator();
    ui.label(RichText::new("Alignment").size(16.).strong());
    line(
        ui,
        "Variable sites",
        a.sites.iter().filter(|s| s.variable).count().to_string(),
    );
    line(
        ui,
        "Sites with gaps",
        a.sites.iter().filter(|s| s.gaps > 0).count().to_string(),
    );
    line(ui, "Selected rows", a.selection.len().to_string());
    if !row.note.is_empty() {
        ui.separator();
        ui.label(RichText::new("Notes").size(16.).strong());
        ui.label(RichText::new(&row.note).color(p.muted).size(13.));
    }
}

pub fn show(ctx: &Context, a: &mut App) {
    let p = palette(ctx.style().visuals.dark_mode);
    let frame = |fill| {
        Frame::new()
            .fill(fill)
            .inner_margin(Margin::symmetric(15, 0))
    };
    TopBottomPanel::top("title")
        .exact_height(64.)
        .frame(frame(p.bg))
        .show(ctx, |ui| header(ui, a, &p));
    TopBottomPanel::top("tools")
        .exact_height(47.)
        .frame(frame(p.surface))
        .show(ctx, |ui| tools(ui, a, &p));
    TopBottomPanel::bottom("status")
        .exact_height(31.)
        .frame(frame(p.bg))
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                if crate::helper_apps::indicator(ui) {
                    a.next = Some(Helpers)
                }
                if a.input.count > 0 && ui.button(format!("× {}  Cancel", a.input.count)).clicked()
                {
                    a.input.count = 0
                }
                if a.busy() {
                    ui.spinner();
                    a.progress(ui);
                }
                let c = if a.error { rgb(0xe45a48) } else { p.muted };
                let label = match (a.range, a.mask.as_slice()) {
                    (Some((lo, hi)), _) if lo != hi => Some(format!("Sites {}–{}", lo + 1, hi + 1)),
                    (Some((lo, _)), _) => Some(format!("Site {}", lo + 1)),
                    (None, []) => None,
                    (None, [j]) => Some(format!("Site {}", j + 1)),
                    (None, sites) => Some(format!("{} sites", sites.len())),
                };
                if a.tab == Tab::Alignment
                    && let Some(label) = label
                    && ui
                        .button(format!("{label} ×"))
                        .on_hover_text("Clear site selection")
                        .clicked()
                {
                    a.range = None;
                    a.mask.clear();
                    a.input.column_anchor = None;
                }
                ui.allocate_ui(vec2((ui.available_width() - 315.).max(90.), 24.), |ui| {
                    ui.add(Label::new(RichText::new(&a.status).size(13.).color(c)).truncate())
                        .on_hover_text(&a.status);
                });
                if a.tab == Tab::Alignment {
                    ui.with_layout(Layout::right_to_left(eframe::egui::Align::Center), |ui| {
                        let r = &a.a.rows[a.row];
                        let pos = r.seq.iter().take(a.col + 1).filter(|&&b| b != b'-').count();
                        ui.label(
                            RichText::new(format!(
                                "Row {}    /    Site {}    /    Residue {}",
                                a.row + 1,
                                a.col + 1,
                                pos
                            ))
                            .size(13.)
                            .color(p.muted),
                        );
                        if a.overwrite {
                            ui.colored_label(p.blue, "Overwrite");
                        }
                    });
                }
            });
        });
    if a.prefs.side && a.tab == Tab::Alignment {
        SidePanel::right("inspector")
            .exact_width(232.)
            .resizable(false)
            .frame(frame(p.bg).inner_margin(16.))
            .show(ctx, |ui| {
                ui.spacing_mut().scroll.floating = false;
                ScrollArea::vertical().show(ui, |ui| {
                    inspector(ui, a, &p);
                });
            });
    }
    CentralPanel::default()
        .frame(Frame::new().fill(p.surface))
        .show(ctx, |ui| match a.tab {
            Tab::Alignment => crate::grid::show(ui, a, &p),
            Tab::Tree => crate::plots::tree(ui, a, &p),
            Tab::Dot => crate::plots::dot(ui, a, &p),
        });
}
