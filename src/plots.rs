use crate::{app::App, chrome::Palette};
use eframe::egui::*;
use seaview::tree::Node;

struct LayoutTree<'a> {
    ui: &'a Ui,
    p: &'a Palette,
    scaled: bool,
    step: f32,
    scale: f32,
    next: f32,
    rotate: Option<Vec<usize>>,
}
impl LayoutTree<'_> {
    fn branch(&mut self, n: &Node, x: f32, path: &mut Vec<usize>) -> f32 {
        let draw = self.ui.painter();
        let stroke = Stroke::new(1.4_f32, self.p.muted);
        if n.children.is_empty() {
            let y = self.next;
            self.next += self.step;
            draw.text(
                pos2(x + 9., y),
                Align2::LEFT_CENTER,
                &n.label,
                FontId::proportional(14.),
                self.p.text,
            );
            draw.circle_filled(pos2(x, y), 3., self.p.blue);
            return y;
        }
        let mut first = 0.;
        let mut last = 0.;
        for (i, c) in n.children.iter().enumerate() {
            path.push(i);
            let child_x = x + c.edge(self.scaled) * self.scale;
            let y = self.branch(c, child_x, path);
            path.pop();
            if i == 0 {
                first = y
            }
            last = y;
            draw.hline(x..=child_x, y, stroke);
        }
        draw.vline(x, first..=last, stroke);
        let y = (first + last) * 0.5;
        let at = pos2(x, y);
        let r = self
            .ui
            .interact(
                Rect::from_center_size(at, vec2(12., 12.)),
                self.ui.id().with(&path),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        draw.circle_filled(at, if r.hovered() { 5. } else { 3. }, self.p.blue);
        if r.clicked() {
            self.rotate = Some(path.clone())
        }
        draw.text(
            at + vec2(5., 0.),
            Align2::LEFT_CENTER,
            &n.label,
            FontId::proportional(11.),
            self.p.muted,
        );
        y
    }
}
pub fn tree(ui: &mut Ui, a: &mut App, p: &Palette) {
    let Some(root) = &mut a.tree else { return };
    let width = (ui.available_width() - 50.).max(650.) * a.tree_zoom;
    let step = 25. * a.tree_zoom;
    ScrollArea::both()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(
                vec2(width + 50., step * root.leaves() as f32 + 40.),
                Sense::hover(),
            );
            let scaled = a.prefs.scaled && root.height(true) > 0.;
            let mut layout = LayoutTree {
                ui,
                p,
                scaled,
                scale: (width - 190.) / root.height(scaled).max(1e-12),
                step,
                next: rect.top() + 28.,
                rotate: None,
            };
            layout.branch(root, rect.left() + 30., &mut vec![]);
            if let Some(path) = layout.rotate {
                root.flip(&path);
                a.tree_dirty = true;
            }
        });
}

pub fn dot(ui: &mut Ui, a: &mut App, p: &Palette) {
    let [x, y] = a.pair;
    let (rx, ry) = (&a.a.rows[x], &a.a.rows[y]);
    let k = a.prefs.word;
    ui.add_space(12.);
    ui.horizontal_centered(|ui| {
        ui.vertical_centered(|ui| {
            ui.label(format!(
                "{}  ×  {}     ·     Ungapped sequences",
                rx.name, ry.name
            ));
            if a.dot_cache
                .as_ref()
                .is_none_or(|(i, j, w, _)| (*i, *j, *w) != (x, y, k))
            {
                let seq = |s: &[u8]| {
                    s.iter()
                        .filter(|&&b| b != b'-')
                        .map(u8::to_ascii_uppercase)
                        .collect::<Vec<_>>()
                };
                let (u, v) = (seq(&rx.seq), seq(&ry.seq));
                if u.len() < k || v.len() < k {
                    ui.label("Choose a shorter match length.");
                    return;
                }
                if u.len().saturating_mul(v.len()) > 25_000_000 {
                    ui.label("Dot plot is limited to 25 million comparisons.");
                    return;
                }
                let (w, h) = (u.len().min(1200), v.len().min(1200));
                let mut pixels = vec![Color32::TRANSPARENT; w * h];
                for (j, b) in v.windows(k).enumerate() {
                    for (i, c) in u.windows(k).enumerate() {
                        if b == c {
                            for d in 0..k {
                                pixels[(j + d) * h / v.len() * w + (i + d) * w / u.len()] =
                                    Color32::WHITE;
                            }
                        }
                    }
                }
                let texture = ui.ctx().load_texture(
                    "matches",
                    ColorImage::new([w, h], pixels),
                    TextureOptions::NEAREST,
                );
                a.dot_cache = Some((x, y, k, texture));
            }
            let t = &a.dot_cache.as_ref().unwrap().3;
            let size = t.size_vec2();
            let factor =
                (ui.available_width() / size.x).min((ui.available_height() - 25.) / size.y);
            let r = ui.add(
                Image::new(t)
                    .fit_to_exact_size(size * factor)
                    .tint(p.blue)
                    .bg_fill(p.bg),
            );
            ui.painter()
                .rect_stroke(r.rect, 0, Stroke::new(1.0_f32, p.line), StrokeKind::Inside);
        });
    });
}
