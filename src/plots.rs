use crate::{app::App, chrome::Palette};
use eframe::egui::*;
use seaview::{Result, tree::Node};
use std::{collections::HashSet, f32::consts::TAU, fmt::Write};

#[derive(Default, Copy, Clone, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Rotate,
    Reroot,
    Select,
    Focus,
}
impl Tool {
    pub fn name(self) -> &'static str {
        match self {
            Self::Rotate => "Rotate",
            Self::Reroot => "Reroot",
            Self::Select => "Select rows",
            Self::Focus => "Show subtree",
        }
    }
}
#[derive(Default)]
pub struct View {
    pub circular: bool,
    pub tool: Tool,
    pub focus: Vec<usize>,
    pub hide_support: bool,
    pub undo: Vec<Node>,
}
struct Point {
    at: Pos2,
    label_pos: Pos2,
    angle: f32,
    left: bool,
    label: String,
    tip: bool,
    path: Vec<usize>,
    selected: bool,
}
struct Diagram {
    size: Vec2,
    lines: Vec<[Pos2; 2]>,
    guides: Vec<[Pos2; 2]>,
    points: Vec<Point>,
    scale: f32,
    step: f32,
    circular: bool,
    scaled: bool,
    next: f32,
    hide_support: bool,
}
impl Diagram {
    fn position(&self, r: f32, k: f32) -> Pos2 {
        if self.circular {
            (self.size / 2. + Vec2::angled(k) * r).to_pos2()
        } else {
            pos2(24. + r, 24. + k)
        }
    }
    fn visit(&mut self, n: &Node, r: f32, path: &mut Vec<usize>, selected: &HashSet<&str>) -> f32 {
        let tip = n.children.is_empty();
        let k = if tip {
            let k = self.next;
            self.next += self.step;
            k
        } else {
            let mut first = 0.;
            let mut last = 0.;
            for (i, c) in n.children.iter().enumerate() {
                let end = r + c.edge(self.scaled) * self.scale;
                path.push(i);
                let k = self.visit(c, end, path, selected);
                path.pop();
                if i == 0 {
                    first = k
                }
                last = k;
                self.lines
                    .push([self.position(r, k), self.position(end, k)]);
            }
            let segments = if self.circular {
                ((last - first) * 32.).ceil().max(1.) as usize
            } else {
                1
            };
            for j in 0..segments {
                let pos = |i| self.position(r, first + (last - first) * i as f32 / segments as f32);
                self.lines.push([pos(j), pos(j + 1)])
            }
            (first + last) / 2.
        };
        let at = self.position(r, k);
        let left = self.circular && k.cos() < 0.;
        let label_pos = at + vec2(if left { -8. } else { 8. }, if tip { 0. } else { -7. });
        self.points.push(Point {
            at,
            label_pos,
            angle: k,
            left,
            label: if !tip && self.hide_support {
                String::new()
            } else {
                n.label.clone()
            },
            tip,
            path: path.clone(),
            selected: tip && selected.contains(n.label.as_str()),
        });
        k
    }
    fn new(
        root: &Node,
        view: &View,
        scaled: bool,
        zoom: f32,
        width: f32,
        selected: &HashSet<&str>,
    ) -> Self {
        let circular = view.circular;
        let n = root.leaves() as f32;
        let margin = root
            .tips()
            .iter()
            .map(|s| s.chars().count())
            .max()
            .unwrap_or(0) as f32
            * 10.
            + 40.;
        let radius = ((width * 0.5 - margin).clamp(165., 270.).max(n * 4.6)) * zoom;
        let span = if circular {
            radius
        } else {
            (width - margin - 58.).max(300.) * zoom
        };
        let radius = radius.max(n * 4.6);
        let size = if circular {
            vec2((radius + margin) * 2., radius * 2. + 60.)
        } else {
            vec2(span + margin + 48., n * 25. * zoom + 48.)
        };
        let scaled = scaled && root.height(true) > 0.;
        let mut d = Self {
            size,
            lines: vec![],
            guides: vec![],
            points: vec![],
            scale: span / root.height(scaled).max(1e-12),
            step: if circular { TAU / n } else { 25. * zoom },
            circular,
            scaled,
            next: if circular { TAU / (2. * n) } else { 0. },
            hide_support: view.hide_support,
        };
        d.visit(root, 0., &mut view.focus.clone(), selected);
        if circular {
            for left in [true, false] {
                let mut side: Vec<_> = d
                    .points
                    .iter_mut()
                    .filter(|p| p.tip && p.left == left)
                    .collect();
                side.sort_by(|a, b| a.angle.sin().total_cmp(&b.angle.sin()));
                let count = side.len() as f32;
                let center = size / 2.;
                let xmax = center.x + if left { -radius } else { radius };
                for (i, p) in side.into_iter().enumerate() {
                    let rim = (center + Vec2::angled(p.angle) * span).to_pos2();
                    let y = center.y + radius * (2. * (i as f32 + 0.5) / count - 1.);
                    let end = pos2(xmax, y);
                    d.guides.extend([[p.at, rim], [rim, end]]);
                    p.label_pos = end + vec2(if left { -8. } else { 8. }, 0.);
                }
            }
        }
        d.place_labels();
        d
    }
    fn place_labels(&mut self) {
        let mut occupied = vec![];
        for p in &self.points {
            occupied.push(Rect::from_center_size(p.at, Vec2::splat(9.)));
            if p.tip {
                let size = vec2(p.label.chars().count() as f32 * 9., 16.);
                let anchor = if p.left {
                    Align2::RIGHT_CENTER
                } else {
                    Align2::LEFT_CENTER
                };
                occupied.push(anchor.anchor_size(p.label_pos, size))
            }
        }
        for p in self
            .points
            .iter_mut()
            .filter(|p| !p.tip && !p.label.is_empty())
        {
            let size = vec2(p.label.chars().count() as f32 * 7. + 2., 13.);
            let mut placed = false;
            for dy in [-8., 8., 0., -16., 16.] {
                for left in [true, false] {
                    let pos = p.at + vec2(if left { -6. } else { 6. }, dy);
                    let anchor = if left {
                        Align2::RIGHT_CENTER
                    } else {
                        Align2::LEFT_CENTER
                    };
                    let area = anchor.anchor_size(pos, size);
                    if area.left() >= 0.
                        && area.right() < self.size.x
                        && !occupied.iter().any(|r| r.intersects(area))
                    {
                        p.left = left;
                        p.label_pos = pos;
                        occupied.push(area);
                        placed = true;
                        break;
                    }
                }
                if placed {
                    break;
                }
            }
        }
    }
    fn svg(&self) -> String {
        let mut s = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" font-family=\"Hack, monospace\"><rect width=\"100%\" height=\"100%\" fill=\"white\"/><path stroke=\"#63768a\" fill=\"none\" stroke-width=\"1.4\" d=\"",
            self.size.x, self.size.y
        );
        for [a, b] in &self.lines {
            write!(s, "M{} {}L{} {} ", a.x, a.y, b.x, b.y).unwrap()
        }
        s.push_str("\"/>");
        for [a, b] in &self.guides {
            writeln!(
                s,
                "<path stroke=\"#cad5df\" stroke-dasharray=\"3 3\" d=\"M{} {}L{} {}\"/>",
                a.x, a.y, b.x, b.y
            )
            .unwrap()
        }
        for p in &self.points {
            let color = if p.selected { "#0864db" } else { "#18283e" };
            let text = p
                .label
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            writeln!(s,"<circle cx=\"{}\" cy=\"{}\" r=\"3\" fill=\"#287bca\"/><text x=\"{}\" y=\"{}\" text-anchor=\"{}\" font-size=\"{}\" fill=\"{color}\">{text}</text>",p.at.x,p.at.y,p.label_pos.x,p.label_pos.y+4.,if p.left{"end"}else{"start"},if p.tip{14}else{11}).unwrap();
        }
        s.push_str("</svg>");
        s
    }
}
pub fn render(root: &Node, circular: bool) -> String {
    Diagram::new(
        root,
        &View {
            circular,
            ..Default::default()
        },
        true,
        1.,
        1000.,
        &HashSet::new(),
    )
    .svg()
}
pub fn pdf(svg: &str) -> Result<Vec<u8>> {
    use svg2pdf::usvg;
    let mut options = usvg::Options::default();
    options
        .fontdb_mut()
        .load_font_data(epaint_default_fonts::HACK_REGULAR.to_vec());
    options.fontdb_mut().set_monospace_family("Hack");
    let tree = usvg::Tree::from_str(svg, &options).map_err(|e| e.to_string())?;
    svg2pdf::to_pdf(&tree, Default::default(), Default::default()).map_err(|e| e.to_string())
}
fn diagram(a: &App, width: f32) -> Option<Diagram> {
    let root = a.tree.as_ref()?.at(&a.view.focus)?;
    let mut names = HashSet::new();
    if !a.standalone {
        names.extend(a.selection.iter().map(|&i| a.a.rows[i].name.as_str()))
    }
    Some(Diagram::new(
        root,
        &a.view,
        a.prefs.scaled,
        a.tree_zoom,
        width,
        &names,
    ))
}
pub fn export(a: &App, pdf_file: bool) -> Result<()> {
    let ext = if pdf_file { "pdf" } else { "svg" };
    let Some(path) = rfd::FileDialog::new()
        .set_file_name(format!("tree.{ext}"))
        .add_filter("Tree graphic", &[ext])
        .save_file()
    else {
        return Ok(());
    };
    let svg = diagram(a, 1000.).ok_or("No tree")?.svg();
    if pdf_file {
        seaview::write_bytes(&path, &pdf(&svg)?)
    } else {
        seaview::write_file(&path, &svg)
    }
}
pub fn tree(ui: &mut Ui, a: &mut App, p: &Palette) {
    let width = if a.view.circular {
        ui.available_width().min(ui.available_height() + 300.)
    } else {
        ui.available_width()
    };
    let Some(d) = diagram(a, width - 18.) else {
        return;
    };
    let mut click = None;
    ScrollArea::both()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let (area, _) = ui.allocate_exact_size(d.size.max(ui.available_size()), Sense::hover());
            let area = Rect::from_center_size(area.center(), d.size);
            let origin = area.min.to_vec2();
            let paint = ui.painter();
            for [x, y] in d.guides {
                paint.extend(Shape::dashed_line(
                    &[x + origin, y + origin],
                    Stroke::new(0.85_f32, p.muted.gamma_multiply(0.52)),
                    3.,
                    3.,
                ));
            }
            for [x, y] in d.lines {
                paint.line_segment([x + origin, y + origin], Stroke::new(1.4_f32, p.muted));
            }
            for node in d.points {
                let pos = origin.to_pos2() + node.at.to_vec2();
                let label = paint.text(
                    node.label_pos + origin,
                    if node.left {
                        Align2::RIGHT_CENTER
                    } else {
                        Align2::LEFT_CENTER
                    },
                    &node.label,
                    FontId::proportional(if node.tip { 14. } else { 11. }),
                    if node.selected {
                        p.blue
                    } else if node.tip {
                        p.text
                    } else {
                        p.muted
                    },
                );
                let hit = Rect::from_center_size(pos, Vec2::splat(14.));
                if node.tip
                    && ui
                        .interact(label, ui.id().with(("label", &node.path)), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                {
                    click = Some((node.path.clone(), true))
                }
                let r = ui
                    .interact(hit, ui.id().with(&node.path), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                paint.circle_filled(
                    pos,
                    if r.hovered() || node.selected { 5. } else { 3. },
                    if node.selected || !node.tip {
                        p.blue
                    } else {
                        p.muted
                    },
                );
                if r.hovered()
                    && let Some(n) = a.tree.as_ref().and_then(|t| t.at(&node.path))
                {
                    let distance = n
                        .length
                        .map(|d| format!(" · length {d:.5}"))
                        .unwrap_or_default();
                    r.clone().on_hover_text(format!(
                        "{}{} · {} tips",
                        n.label,
                        distance,
                        n.leaves()
                    ));
                }
                if r.clicked() {
                    click = Some((node.path, node.tip))
                }
            }
        });
    if let Some((path, tip)) = click
        && !a.busy()
    {
        let tool = if tip && a.view.tool == Tool::Rotate {
            Tool::Select
        } else {
            a.view.tool
        };
        let root = a.tree.as_mut().unwrap();
        match tool {
            Tool::Focus => a.view.focus = path,
            Tool::Select if a.standalone => {
                a.message("Open a tree from an alignment to link rows", false)
            }
            Tool::Select => {
                let tips = root.at(&path).unwrap().tips();
                let rows: Vec<_> =
                    a.a.rows
                        .iter()
                        .enumerate()
                        .filter_map(|(i, r)| tips.contains(&r.name.as_str()).then_some(i))
                        .collect();
                if rows.is_empty() {
                    a.message("No matching row names", true)
                } else {
                    a.select(rows[0], Modifiers::NONE);
                    a.selection = rows;
                    a.reveal = true;
                    a.message(format!("{} linked rows selected", a.selection.len()), false)
                }
            }
            Tool::Rotate | Tool::Reroot => {
                let prev = root.clone();
                if tool == Tool::Rotate {
                    root.flip(&path)
                } else if let Err(e) = root.reroot(&path) {
                    a.message(e, true);
                    return;
                }
                if *root != prev {
                    a.view.undo.push(prev);
                    a.tree_dirty = true;
                    a.view.focus.clear()
                }
            }
        }
    }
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
