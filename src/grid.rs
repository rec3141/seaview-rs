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

pub fn show(ui: &mut Ui, a: &mut App, p: &Palette) {
    let area = ui.max_rect();
    let cw = (17. * a.prefs.zoom).round();
    let rh = (24. * a.prefs.zoom).round();
    let left = area.left() + f32::from(a.prefs.name_width).min(area.width() * 0.5);
    let top = area.top() + 79.;
    let grid = Rect::from_min_max(
        pos2(left, top),
        area.max - vec2(11., if a.prefs.overview { 56. } else { 11. }),
    );
    let cols = a.sites.len();
    let rows = a.a.rows.len();
    let size = vec2(cw * cols as f32, rh * (rows + a.a.meta.tracks.len()) as f32);
    let limit = (size - grid.size()).max(Vec2::ZERO);
    let response = ui.allocate_rect(area, Sense::click_and_drag());
    let pointer = response.interact_pointer_pos().or(response.hover_pos());
    let mods = ui.input(|i| i.modifiers);
    if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta);
        a.scroll -= scroll;
        if ui.input(|i| i.zoom_delta() != 1.) {
            a.prefs.zoom = (a.prefs.zoom * ui.input(|i| i.zoom_delta())).clamp(0.6, 2.);
        }
    }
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
    let origin = ui.input(|i| i.pointer.press_origin());
    if let Some(pt) = pointer
        && (response.clicked() || response.dragged())
    {
        let start = origin.unwrap_or(pt);
        if a.prefs.overview && overview.contains(start) {
            a.scroll.x = (pt.x - overview.left()) / overview.width() * size.x - grid.width() / 2.;
        } else if vert.contains(start) {
            a.scroll.y = (pt.y - grid.top()) / grid.height() * size.y - grid.height() / 2.;
        } else if horiz.contains(start) {
            a.scroll.x = (pt.x - grid.left()) / grid.width() * size.x - grid.width() / 2.;
        } else if start.y >= top && start.y < grid.bottom() {
            let i = (((pt.y - top + a.scroll.y) / rh) as usize).min(rows - 1);
            if pt.x < left {
                if response.dragged() {
                    let from = (((start.y - top + a.scroll.y) / rh) as usize).min(rows - 1);
                    a.selection = (from.min(i)..=from.max(i)).collect();
                    a.row = i;
                } else {
                    a.select(i, mods);
                    if response.double_clicked() {
                        a.next = Some(Action::Rename);
                    }
                }
            } else {
                if a.selection.contains(&i) {
                    a.row = i;
                } else {
                    a.select(i, mods);
                }
                a.col = (((pt.x - left + a.scroll.x) / cw) as usize).min(cols - 1);
            }
        } else if start.y < top && start.x >= left {
            let index = |x: f32| (((x - left + a.scroll.x) / cw) as usize).min(cols - 1);
            let from = index(start.x);
            a.col = index(pt.x);
            a.mask.clear();
            a.range = if response.dragged() {
                Some((from.min(a.col), from.max(a.col)))
            } else {
                None
            };
        }
    }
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
    if let Some((lo, hi)) = a.range {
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
