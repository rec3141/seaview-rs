use crate::{
    app::{Action, App, Colors},
    chrome::{Palette, rgb},
};
use eframe::egui::*;

pub fn residue(b: u8, protein: bool, p: &Palette, colors: &[usize; 4]) -> (Color32, Color32) {
    let index = if protein {
        match b {
            b'K' | b'R' => 1,
            b'D' | b'E' => 3,
            b'G' | b'P' => 2,
            b'S' | b'T' | b'N' | b'Q' => 0,
            b'A' | b'F' | b'I' | b'L' | b'M' | b'V' | b'W' => 4,
            b'H' | b'Y' | b'C' => 5,
            _ => 6,
        }
    } else {
        match b {
            b'A' => colors[0],
            b'C' => colors[1],
            b'G' => colors[2],
            b'T' | b'U' => colors[3],
            _ => 6,
        }
    };
    swatch(index, p)
}

pub fn swatch(group: usize, p: &Palette) -> (Color32, Color32) {
    let (bg, fg, db, df) = match group {
        0 => (0xd7f3e9, 0x087957, 0x183e37, 0x6cdeb3),
        1 => (0xdceaff, 0x215fb9, 0x1a3354, 0x83bbff),
        2 => (0xffefcd, 0x9d600a, 0x463720, 0xffc967),
        3 => (0xffe0e4, 0xbf394f, 0x462732, 0xff98a5),
        4 => (0xeae3ff, 0x7452b8, 0x332958, 0xc8adff),
        5 => (0xcff2f5, 0x167887, 0x213f47, 0x94eaff),
        _ => return (p.bg, p.muted),
    };
    if p.dark {
        (rgb(db), rgb(df))
    } else {
        (rgb(bg), rgb(fg))
    }
}

pub enum Drag {
    Rows(usize),
    Move(usize),
    Sites { anchor: usize, other: Vec<usize> },
    Cells,
    Vertical,
    Horizontal,
    Overview,
}
fn begin_sites(a: &App, col: usize, add: bool) -> Drag {
    let mut other = a.marked();
    if !add {
        let runs = seaview::metadata::intervals(&other);
        for (lo, hi) in runs {
            if col == lo || col == hi {
                other.retain(|&j| j < lo || j > hi);
                return Drag::Sites {
                    anchor: if col == lo { hi } else { lo },
                    other,
                };
            }
        }
        other.clear();
    }
    Drag::Sites { anchor: col, other }
}
fn set_sites(a: &mut App, anchor: usize, end: usize, other: &[usize]) {
    a.col = end;
    a.input.column_anchor = Some(anchor);
    let (lo, hi) = (anchor.min(end), anchor.max(end));
    if other.is_empty() {
        a.range = Some((lo, hi));
        a.mask.clear()
    } else {
        a.range = None;
        a.mask = other.to_vec();
        a.mask.extend(lo..=hi);
        a.mask.sort_unstable();
        a.mask.dedup()
    }
}
fn row_click(a: &mut App, i: usize, m: Modifiers) {
    if !a.prefs.keys.classic {
        a.select(i, m)
    } else if m.shift {
        a.select(i, Modifiers::NONE)
    } else if m.command || m.alt {
        a.select(i, Modifiers::SHIFT)
    } else {
        a.select(i, Modifiers::COMMAND)
    }
}
fn edge_rate(x: f32, lo: f32, hi: f32) -> f32 {
    ((x - hi + 16.).max(0.) - (lo + 16. - x).max(0.)).clamp(-36., 36.)
}

fn pointer(ui: &mut Ui, a: &mut App, area: Rect, grid: Rect, overview: Rect, cell: Vec2) {
    use crate::chrome::option;
    let response = ui.allocate_rect(area, Sense::click_and_drag());
    let mods = ui.input(|i| i.modifiers);
    let pt = response
        .interact_pointer_pos()
        .or_else(|| ui.input(|i| i.pointer.latest_pos()));
    let rows = a.a.rows.len();
    let cols = a.sites.len();
    let row = |p: Pos2, scroll: Vec2| ((p.y - grid.top() + scroll.y) / cell.y) as usize;
    let col =
        |p: Pos2, scroll: Vec2| (((p.x - grid.left() + scroll.x) / cell.x) as usize).min(cols - 1);
    let names = Rect::from_min_max(pos2(area.left(), grid.top()), grid.left_bottom());
    let header = Rect::from_min_max(pos2(grid.left(), area.top()), grid.right_top());
    let vert = Rect::from_min_max(grid.right_top(), grid.right_bottom() + vec2(11., 0.));
    let horiz = Rect::from_min_size(grid.left_bottom(), vec2(grid.width(), 11.));
    let editable = a.reference.is_none() && a.nucleotide.is_none() && !a.busy();
    if response.hovered() {
        a.scroll -= ui.input(|i| i.smooth_scroll_delta);
        if let Some(p) = pt {
            let i = row(p, a.scroll);
            let j = col(p, a.scroll);
            let zoom = ui.input(|i| i.zoom_delta());
            if zoom != 1. {
                a.prefs.zoom = (a.prefs.zoom * zoom).clamp(0.6, 2.);
                let offset = (p - grid.min).max(Vec2::ZERO);
                a.scroll = (a.scroll + offset) * (metrics(a.prefs.zoom) / cell) - offset;
                a.reveal = false;
                ui.ctx().request_repaint()
            }
            if names.contains(p) && a.selection.contains(&i) && editable {
                ui.ctx().set_cursor_icon(CursorIcon::Grab)
            }
            if header.contains(p) && a.range.is_some_and(|(l, h)| j == l || j == h) {
                ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal)
            }
            if (names.contains(p) || grid.contains(p))
                && (rows..rows + a.a.meta.tracks.len()).contains(&i)
                && editable
            {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand)
            }
        }
    }
    if response.secondary_clicked()
        && let Some(p) = pt
    {
        let i = row(p, a.scroll);
        a.input.context_track = None;
        if names.contains(p) || grid.contains(p) {
            if i < rows {
                if !a.selection.contains(&i) {
                    a.select(i, Modifiers::NONE)
                } else {
                    a.row = i
                }
                if grid.contains(p) {
                    a.col = col(p, a.scroll)
                }
            } else if i - rows < a.a.meta.tracks.len() {
                a.input.context_track = Some(i - rows)
            }
        } else if header.contains(p) {
            let j = col(p, a.scroll);
            if a.marked().binary_search(&j).is_err() {
                set_sites(a, j, j, &[])
            }
        }
    }
    response.context_menu(|ui| {
        if let Some(i) = a.input.context_track {
            if editable {
                option(ui, a, "Edit annotation…", Action::Track(i))
            }
            option(ui, a, "Alignment data…", Action::Organize);
            return;
        }
        ui.weak(format!(
            "{} selected · site {}",
            a.selection.len(),
            a.col + 1
        ));
        option(ui, a, "Copy as FASTA", Action::Copy);
        option(ui, a, "Save selection…", Action::ExportSelection);
        option(ui, a, "Statistics…", Action::Stats(true));
        if editable {
            ui.separator();
            option(ui, a, "Edit sequence…", Action::Rename);
            option(ui, a, "Duplicate row", Action::Duplicate);
            option(ui, a, "Insert gap", Action::Gap);
            option(ui, a, "Remove gap on left", Action::Back);
            option(ui, a, "Site sets and annotations…", Action::Organize);
            if !a.mask.is_empty() || a.range.is_some() {
                option(ui, a, "Delete marked columns", Action::DeleteRange)
            }
        }
    });
    let released = response.drag_stopped();
    let Some(p) = pt else {
        if released {
            a.input.drag = None;
        }
        return;
    };
    if response.middle_clicked() && names.contains(p) && editable {
        a.next = Some(Action::DropRows(row(p, a.scroll).min(rows)));
        return;
    }
    if response.drag_started_by(PointerButton::Primary) || response.clicked() {
        let start = ui.input(|i| i.pointer.press_origin()).unwrap_or(p);
        let i = row(start, a.scroll);
        let j = col(start, a.scroll);
        a.input.drag = None;
        if a.prefs.overview && overview.contains(start) {
            a.input.drag = Some(Drag::Overview)
        } else if vert.contains(start) {
            a.input.drag = Some(Drag::Vertical)
        } else if horiz.contains(start) {
            a.input.drag = Some(Drag::Horizontal)
        } else if header.contains(start) {
            if response.clicked() {
                if mods.command || a.prefs.keys.classic {
                    let mut sites = a.marked();
                    match sites.binary_search(&j) {
                        Ok(k) => {
                            sites.remove(k);
                        }
                        Err(k) => sites.insert(k, j),
                    }
                    a.mask = sites;
                    a.range = None;
                    a.input.column_anchor = Some(j)
                } else if mods.shift {
                    set_sites(a, a.input.column_anchor.unwrap_or(a.col), j, &[])
                } else {
                    a.mask.clear();
                    a.range = None;
                    a.input.column_anchor = None
                }
                a.col = j;
            } else {
                a.input.drag = Some(begin_sites(a, j, mods.command))
            }
        } else if names.contains(start) || grid.contains(start) {
            if i >= rows {
                if response.clicked() && i - rows < a.a.meta.tracks.len() && editable {
                    a.next = Some(Action::Track(i - rows))
                }
            } else if names.contains(start) {
                if response.clicked() {
                    row_click(a, i, mods);
                    if response.double_clicked() && editable {
                        a.next = Some(Action::Rename)
                    }
                } else if editable && a.selection.contains(&i) && !mods.shift && !mods.command {
                    a.input.drag = Some(Drag::Move(i))
                } else {
                    a.input.drag = Some(Drag::Rows(i))
                }
            } else {
                if a.selection.contains(&i) {
                    a.row = i
                } else {
                    a.select(i, mods)
                }
                a.col = j;
                a.input.column_anchor = None;
                if !response.clicked() {
                    a.input.drag = Some(Drag::Cells)
                }
            }
        }
    }
    if !response.dragged_by(PointerButton::Primary) && !response.clicked() && !released {
        return;
    }
    let Some(mut drag) = a.input.drag.take() else {
        return;
    };
    if !response.clicked() && !released {
        let dx = if matches!(drag, Drag::Sites { .. } | Drag::Cells) {
            edge_rate(p.x, grid.left(), grid.right())
        } else {
            0.
        };
        let dy = if matches!(drag, Drag::Rows(_) | Drag::Move(_) | Drag::Cells) {
            edge_rate(p.y, grid.top(), grid.bottom())
        } else {
            0.
        };
        if dx != 0. || dy != 0. {
            a.scroll = (a.scroll + vec2(dx, dy) * ui.input(|i| i.stable_dt.min(0.05)) * 30.)
                .max(Vec2::ZERO);
            ui.ctx().request_repaint()
        }
    }
    let i = row(p, a.scroll).min(rows - 1);
    let j = col(p, a.scroll);
    match &mut drag {
        Drag::Rows(start) => {
            a.anchor = *start;
            a.selection = ((*start).min(i)..=(*start).max(i)).collect();
            a.row = i
        }
        Drag::Move(target) => {
            *target = (((p.y - grid.top() + a.scroll.y) / cell.y).round() as usize).min(rows);
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing)
        }
        Drag::Sites { anchor, other } => set_sites(a, *anchor, j, other),
        Drag::Cells => {
            if !a.selection.contains(&i) {
                a.select(i, Modifiers::NONE)
            } else {
                a.row = i
            }
            a.col = j
        }
        Drag::Overview => {
            a.scroll.x = (p.x - overview.left()) / overview.width() * cell.x * cols as f32
                - grid.width() / 2.
        }
        Drag::Vertical => {
            a.scroll.y =
                (p.y - grid.top()) / grid.height() * cell.y * (rows + a.a.meta.tracks.len()) as f32
                    - grid.height() / 2.
        }
        Drag::Horizontal => {
            a.scroll.x =
                (p.x - grid.left()) / grid.width() * cell.x * cols as f32 - grid.width() / 2.
        }
    }
    if released {
        if let Drag::Move(target) = drag
            && editable
        {
            a.next = Some(Action::DropRows(target))
        }
    } else if !response.clicked() {
        a.input.drag = Some(drag)
    }
}
fn metrics(zoom: f32) -> Vec2 {
    vec2((17. * zoom).round(), (24. * zoom).round())
}

pub fn show(ui: &mut Ui, a: &mut App, p: &Palette) {
    let area = ui.max_rect();
    let Vec2 { x: cw, y: rh } = metrics(a.prefs.zoom);
    let left = area.left() + f32::from(a.prefs.name_width).min(area.width() * 0.5);
    let top = area.top() + 79.;
    let grid = Rect::from_min_max(
        pos2(left, top),
        area.max - vec2(11., if a.prefs.overview { 56. } else { 11. }),
    );
    let cols = a.sites.len();
    let rows = a.a.rows.len();
    a.input.page = ((grid.height() / rh) as usize).saturating_sub(1).max(1);
    let size = vec2(cw * cols as f32, rh * (rows + a.a.meta.tracks.len()) as f32);
    let limit = (size - grid.size()).max(Vec2::ZERO);
    if a.reveal {
        let pos = vec2(a.col as f32 * cw, a.row as f32 * rh);
        a.scroll = a.scroll.min(pos).max(pos + vec2(cw, rh) - grid.size());
        a.reveal = false;
    }
    let overview = Rect::from_min_max(
        pos2(area.left() + 14., grid.bottom() + 16.),
        area.max - vec2(14., 11.),
    );
    let vert = Rect::from_min_max(grid.right_top(), grid.right_bottom() + vec2(11., 0.));
    let horiz = Rect::from_min_size(grid.left_bottom(), vec2(grid.width(), 11.));
    pointer(ui, a, area, grid, overview, vec2(cw, rh));
    a.scroll = a.scroll.clamp(Vec2::ZERO, limit);
    let x0 = left - a.scroll.x.round();
    let y0 = top - a.scroll.y.round();
    let first = (a.scroll.x / cw) as usize;
    let last = cols.min(first + (grid.width() / cw).ceil() as usize + 1);
    let upper = (a.scroll.y / rh) as usize;
    let lower = rows.min(upper + (grid.height() / rh).ceil() as usize + 1);
    let paint = ui.painter();
    let header = Rect::from_min_max(area.min, pos2(area.right(), top));
    paint.rect_filled(header, 0, p.bg);
    let label = |y: f32, s: &str| {
        paint.text(
            pos2(area.left() + 15., y),
            Align2::LEFT_CENTER,
            s,
            FontId::proportional(13.),
            p.muted,
        );
    };
    label(top - 64., "Sequence");
    label(top - 39., "Consensus");
    label(top - 15., "Conservation");
    let head = paint.with_clip_rect(Rect::from_min_max(pos2(left, area.top()), grid.right_top()));
    let cell_font = FontId::monospace((14. * a.prefs.zoom).round());
    for j in first..last {
        let x = x0 + j as f32 * cw;
        let mid = x + cw * 0.5;
        if a.mask.binary_search(&j).is_ok() || a.range.is_some_and(|(lo, hi)| j >= lo && j <= hi) {
            head.rect_filled(
                Rect::from_min_size(pos2(x, area.top()), vec2(cw, 79.)),
                0,
                p.highlight,
            );
        }
        let s = a.sites[j];
        if (j + 1) % 10 == 0 || j == 0 || j == a.col {
            let width = cw.max(11. + (j + 1).to_string().len() as f32 * 7.);
            let mid = if j == a.col {
                mid.clamp(left + width / 2., grid.right() - width / 2.)
            } else {
                mid
            };
            if j == a.col {
                head.rect_filled(
                    Rect::from_center_size(pos2(mid, top - 64.), vec2(width, 19.)),
                    5,
                    p.blue,
                );
            }
            if j == a.col || j.abs_diff(a.col) as f32 * cw > width {
                head.text(
                    pos2(mid, top - 64.),
                    Align2::CENTER_CENTER,
                    (j + 1).to_string(),
                    FontId::proportional(11.),
                    if j == a.col { Color32::WHITE } else { p.muted },
                );
            }
        }
        head.text(
            pos2(mid, top - 39.),
            Align2::CENTER_CENTER,
            (s.consensus as char).to_string(),
            cell_font.clone(),
            p.text,
        );
        let h = 16. * s.support;
        head.rect_filled(
            Rect::from_min_size(pos2(x + 1., top - 7. - h), vec2(cw - 2., h)),
            2,
            if s.support >= 0.9 {
                rgb(0x37ac9e)
            } else if s.support >= 0.6 {
                rgb(0x81c8bd)
            } else {
                p.line
            },
        );
    }
    let cells = paint.with_clip_rect(grid);
    let names = paint.with_clip_rect(Rect::from_min_max(
        pos2(area.left(), top),
        grid.left_bottom(),
    ));
    let mut selected_rect = None;
    for i in upper..lower {
        let r = &a.a.rows[i];
        let y = y0 + rh * i as f32;
        let selected = a.selection.contains(&i);
        let reference = a.reference == Some(i);
        let name_rect = Rect::from_min_size(pos2(area.left(), y), vec2(left - area.left(), rh));
        if reference {
            names.rect_filled(name_rect, 0, p.blue);
        } else if selected {
            names.rect_filled(name_rect, 0, p.highlight);
            names.rect_filled(Rect::from_min_size(name_rect.min, vec2(3., rh)), 0, p.blue);
        } else if i % 2 == 1 {
            names.rect_filled(name_rect, 0, p.bg);
        }
        names.text(
            pos2(area.left() + 33., y + rh / 2.),
            Align2::RIGHT_CENTER,
            if reference {
                "REF".into()
            } else {
                (i + 1).to_string()
            },
            FontId::monospace((11. * a.prefs.zoom).min(14.)),
            if reference { Color32::WHITE } else { p.muted },
        );
        names.text(
            pos2(area.left() + 45., y + rh / 2.),
            Align2::LEFT_CENTER,
            &r.name,
            FontId::proportional((13.5 * a.prefs.zoom).clamp(11., 16.)),
            if reference {
                Color32::WHITE
            } else if selected {
                p.blue
            } else {
                p.text
            },
        );
        for j in first..last {
            let x = x0 + j as f32 * cw;
            let rect = Rect::from_min_size(pos2(x, y), vec2(cw, rh));
            let b = r.at(j);
            let (mut bg, mut fg) = residue(b, a.a.protein, p, &a.prefs.palette);
            if a.prefs.colors == Colors::Codon && !a.a.protein {
                let k = j - j % 3;
                let aa = seaview::codon(&[r.at(k), r.at(k + 1), r.at(k + 2)]);
                (bg, fg) = residue(aa, true, p, &a.prefs.palette)
            } else if a.prefs.colors == Colors::Hydropathy && a.a.protein {
                let group = match b {
                    b'I' | b'V' | b'L' | b'F' | b'C' => 3,
                    b'M' | b'A' => 2,
                    b'G' | b'T' | b'S' | b'W' | b'Y' | b'P' => 0,
                    b'H' | b'E' | b'Q' | b'D' | b'N' => 1,
                    b'K' | b'R' => 4,
                    _ => 6,
                };
                (bg, fg) = swatch(group, p)
            }
            let mut ch = if a.prefs.lowercase {
                r.seq.get(j).copied().unwrap_or(b)
            } else {
                b
            } as char;
            if !a.prefs.tiles {
                bg = p.surface;
            }
            if a.prefs.colors == Colors::Plain {
                bg = if i % 2 == 1 { p.bg } else { p.surface };
                fg = p.text;
            }
            let same = match a.reference {
                Some(idx) => idx != i && a.a.rows[idx].at(j) == b,
                None => a.prefs.colors == Colors::Differences && b == a.sites[j].consensus,
            };
            if same && b != b'-' {
                ch = '·';
                bg = p.bg;
                fg = p.muted;
            }
            if j >= r.seq.len() {
                ch = ' ';
                bg = p.surface;
            }
            cells.rect_filled(rect.shrink(0.5), 2, bg);
            cells.text(
                rect.center(),
                Align2::CENTER_CENTER,
                ch.to_string(),
                cell_font.clone(),
                fg,
            );
            if i == a.row && j == a.col {
                selected_rect = Some(rect);
            }
        }
    }
    for (i, (name, text)) in a.a.meta.tracks.iter().enumerate() {
        let y = y0 + rh * ((rows + i) as f32 + 0.5);
        if y + rh < top || y - rh > grid.bottom() {
            continue;
        }
        names.text(
            pos2(area.left() + 15., y),
            Align2::LEFT_CENTER,
            name,
            FontId::proportional(13.),
            p.blue,
        );
        for (j, c) in text.chars().enumerate().take(last).skip(first) {
            cells.text(
                pos2(x0 + (j as f32 + 0.5) * cw, y),
                Align2::CENTER_CENTER,
                c,
                cell_font.clone(),
                p.blue,
            );
        }
    }
    if let Some(Drag::Move(target)) = a.input.drag.as_ref() {
        let y = (y0 + *target as f32 * rh).clamp(top, grid.bottom());
        paint.hline(area.x_range(), y, Stroke::new(2.5_f32, p.blue));
        paint.circle_filled(pos2(area.left() + 6., y), 4., p.blue);
    }
    let visible = if let Some(r) = a.range {
        vec![r]
    } else {
        let start = a.mask.partition_point(|&v| v < first);
        let end = a.mask.partition_point(|&v| v < last);
        seaview::metadata::intervals(&a.mask[start..end])
    };
    for (lo, hi) in visible {
        let r = Rect::from_min_max(
            pos2(x0 + lo as f32 * cw, top),
            pos2(x0 + (hi + 1) as f32 * cw, grid.bottom()),
        );
        cells.rect(
            r,
            0,
            p.blue.gamma_multiply(0.10),
            Stroke::new(1.5_f32, p.blue),
            StrokeKind::Inside,
        );
    }
    if let Some(r) = selected_rect {
        cells.rect_stroke(r, 3, Stroke::new(2.0_f32, p.blue), StrokeKind::Inside);
    }
    paint.vline(
        left,
        area.top()..=grid.bottom(),
        Stroke::new(1.0_f32, p.line),
    );
    paint.hline(area.x_range(), top, Stroke::new(1.0_f32, p.line));
    if limit.y > 0. {
        let h = (grid.height().powi(2) / size.y).max(18.);
        paint.rect_filled(
            Rect::from_min_size(
                vert.min + vec2(2., a.scroll.y / limit.y * (grid.height() - h)),
                vec2(6., h),
            ),
            3,
            p.muted.gamma_multiply(0.55),
        );
    }
    if limit.x > 0. {
        let w = (grid.width().powi(2) / size.x).max(18.);
        paint.rect_filled(
            Rect::from_min_size(
                horiz.min + vec2(a.scroll.x / limit.x * (grid.width() - w), 2.),
                vec2(w, 6.),
            ),
            3,
            p.muted.gamma_multiply(0.55),
        );
    }
    if !a.prefs.overview || limit.x == 0. {
        return;
    }
    paint.rect_filled(overview, 5, p.bg);
    let samples = cols.min(overview.width() as usize);
    let step = overview.width() / samples as f32;
    for j in 0..samples {
        let site = a.sites[j * cols / samples];
        let h = (overview.height() - 6.) * site.support;
        paint.rect_filled(
            Rect::from_min_size(
                pos2(
                    overview.left() + j as f32 * step,
                    overview.bottom() - 3. - h,
                ),
                vec2(step.max(1.), h),
            ),
            0,
            if site.variable {
                rgb(0x8fbdd2)
            } else {
                rgb(0x51b6ae)
            },
        );
    }
    let thumb = Rect::from_min_size(
        overview.min + vec2(a.scroll.x / size.x * overview.width(), 0.),
        vec2(
            (grid.width() / size.x).min(1.) * overview.width(),
            overview.height(),
        ),
    );
    paint.rect(
        thumb,
        4,
        p.blue.gamma_multiply(0.13),
        Stroke::new(1.8_f32, p.blue),
        StrokeKind::Inside,
    );
}
