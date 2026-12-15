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
    pub undo: Vec<(Node, bool)>,
    pub redo: Vec<(Node, bool)>,
}
impl View {
    pub fn record(&mut self, tree: Node, dirty: bool) {
        self.redo.clear();
        self.undo.push((tree, dirty));
        if self.undo.len() > 80 {
            self.undo.remove(0);
        }
    }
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
    let mut choice = None;
    let mut scroll = ScrollArea::both()
        .id_salt("tree")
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
                let r = ui
                    .interact(hit, ui.id().with(&node.path), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                let mut interact = |response: &Response| {
                    if response.clicked() {
                        click = Some((node.path.clone(), node.tip))
                    }
                    response.context_menu(|ui| {
                        for tool in [Tool::Select, Tool::Rotate, Tool::Reroot, Tool::Focus] {
                            if (tool == Tool::Select && a.standalone)
                                || (node.tip && matches!(tool, Tool::Rotate | Tool::Focus))
                                || (node.path.is_empty() && tool == Tool::Reroot)
                            {
                                continue;
                            }
                            if ui.button(tool.name()).clicked() {
                                click = Some((node.path.clone(), node.tip));
                                choice = Some(tool);
                                ui.close()
                            }
                        }
                        if !a.view.focus.is_empty() && ui.button("Show parent").clicked() {
                            a.view.focus.pop();
                            ui.close()
                        }
                    });
                };
                if node.tip {
                    interact(
                        &ui.interact(label, ui.id().with(("label", &node.path)), Sense::click())
                            .on_hover_cursor(CursorIcon::PointingHand),
                    )
                }
                interact(&r);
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
            }
        });
    pinch(ui, &mut scroll, &mut a.tree_zoom, 2.);
    if let Some((path, tip)) = click
        && !a.busy()
    {
        let toggle = ui.input(|i| i.modifiers.command) && !a.standalone;
        let tool = choice.unwrap_or(
            if toggle || tip && matches!(a.view.tool, Tool::Rotate | Tool::Focus) {
                Tool::Select
            } else {
                a.view.tool
            },
        );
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
                    link_rows(a, rows, toggle);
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
                    a.view.record(prev, a.tree_dirty);
                    a.tree_dirty = true;
                    a.view.focus.clear()
                }
            }
        }
    }
}
fn pinch(
    ui: &Ui,
    scroll: &mut eframe::egui::scroll_area::ScrollAreaOutput<()>,
    zoom: &mut f32,
    max: f32,
) {
    let (factor, pointer) = ui.input(|i| (i.zoom_delta(), i.pointer.hover_pos()));
    if factor != 1.
        && let Some(pos) = pointer
        && scroll.inner_rect.contains(pos)
    {
        let before = *zoom;
        *zoom = (*zoom * factor).clamp(0.6, max);
        let relative = pos - scroll.inner_rect.min;
        scroll.state.offset =
            ((scroll.state.offset + relative) * (*zoom / before) - relative).max(Vec2::ZERO);
        scroll.state.store(ui.ctx(), scroll.id);
        ui.ctx().request_repaint();
    }
}

pub(crate) fn link_rows(a: &mut App, mut rows: Vec<usize>, toggle: bool) {
    if toggle {
        if rows.iter().all(|i| a.selection.contains(i)) {
            rows = a
                .selection
                .iter()
                .copied()
                .filter(|i| !rows.contains(i))
                .collect();
            if rows.is_empty() {
                rows.push(a.row)
            }
        } else {
            rows.extend(&a.selection);
            rows.sort_unstable();
            rows.dedup();
        }
    }
    a.select(rows[0], Modifiers::NONE);
    a.selection = rows;
    a.reveal = true;
    a.message(format!("{} linked rows selected", a.selection.len()), false)
}

pub struct DotCache {
    key: (usize, usize, usize),
    texture: TextureHandle,
    // Each occupied texture pixel remembers a real match in alignment coordinates.
    hits: Vec<[u32; 2]>,
}

fn dot_cache(ui: &Ui, a: &App) -> Result<DotCache> {
    let [x, y] = a.pair;
    let k = a.prefs.word;
    let sequence = |index: usize| {
        let row = &a.a.rows[index];
        let map: Vec<_> = row
            .seq
            .iter()
            .enumerate()
            .filter_map(|(i, &c)| (c != b'-').then_some(i))
            .collect();
        let seq: Vec<_> = map.iter().map(|&i| row.at(i)).collect();
        (seq, map)
    };
    let ((u, xcols), (v, ycols)) = (sequence(x), sequence(y));
    if u.len() < k || v.len() < k {
        return Err("Choose a shorter match length.".into());
    }
    if u.len().saturating_mul(v.len()) > 25_000_000 {
        return Err("Dot plot is limited to 25 million comparisons.".into());
    }
    let (w, h) = (u.len().min(1200), v.len().min(1200));
    let mut pixels = vec![Color32::TRANSPARENT; w * h];
    let mut hits = vec![[u32::MAX; 2]; w * h];
    for (j, b) in v.windows(k).enumerate() {
        for (i, c) in u.windows(k).enumerate() {
            if b == c {
                for d in 0..k {
                    let index = (j + d) * h / v.len() * w + (i + d) * w / u.len();
                    pixels[index] = Color32::WHITE;
                    hits[index] = [xcols[i + d] as u32, ycols[j + d] as u32];
                }
            }
        }
    }
    let texture = ui.ctx().load_texture(
        "matches",
        ColorImage::new([w, h], pixels),
        TextureOptions::NEAREST,
    );
    Ok(DotCache {
        key: (x, y, k),
        texture,
        hits,
    })
}
impl DotCache {
    pub(crate) fn nearest(&self, pos: Pos2, rect: Rect) -> Option<[u32; 2]> {
        let [w, h] = self.texture.size();
        let size = rect.width() / w as f32;
        let delta = (pos - rect.min) / size;
        let (x, y) = (delta.x as usize, delta.y as usize);
        let reach = (5. / size).ceil() as usize;
        let mut best = None;
        let mut distance = 5. + size * 0.75;
        for j in y.saturating_sub(reach)..(y + reach + 1).min(h) {
            for i in x.saturating_sub(reach)..(x + reach + 1).min(w) {
                let hit = self.hits[j * w + i];
                let d = (delta - vec2(i as f32 + 0.5, j as f32 + 0.5)).length() * size;
                if hit[0] != u32::MAX && d < distance {
                    best = Some(hit);
                    distance = d
                }
            }
        }
        best
    }
}
pub fn dot(ui: &mut Ui, a: &mut App, p: &Palette) {
    use crate::app::Tab;
    let [x, y] = a.pair;
    let key = (x, y, a.prefs.word);
    if a.dot_cache.as_ref().is_none_or(|d| d.key != key) {
        match dot_cache(ui, a) {
            Ok(cache) => a.dot_cache = Some(cache),
            Err(e) => {
                ui.label(e);
                return;
            }
        }
    }
    let map = a.dot_cache.as_ref().unwrap();
    let size = map.texture.size_vec2();
    let mut jump = None;
    ui.add_space(10.);
    ui.vertical_centered(|ui| {
        ui.label(format!(
            "{}  ×  {}    ·    Click a match to visit both sites",
            a.a.rows[x].name, a.a.rows[y].name
        ));
        let factor = ((ui.available_width() - 16.) / size.x)
            .min((ui.available_height() - 24.) / size.y)
            .max(0.01)
            * a.input.dot_zoom;
        let mut scroll = ScrollArea::both()
            .id_salt("dot")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let r = ui.add(
                    Image::new(&map.texture)
                        .fit_to_exact_size(size * factor)
                        .sense(Sense::click())
                        .tint(p.blue)
                        .bg_fill(p.bg),
                );
                ui.painter().rect_stroke(
                    r.rect,
                    0,
                    Stroke::new(1.0_f32, p.line),
                    StrokeKind::Inside,
                );
                if let Some(pt) = r.hover_pos()
                    && let Some(hit) = map.nearest(pt, r.rect)
                {
                    if r.clicked() {
                        jump = Some(hit)
                    }
                    r.clone()
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(format!("X site {} · Y site {}", hit[0] + 1, hit[1] + 1));
                }
                r.context_menu(|ui| {
                    if ui.button("Swap axes").clicked() {
                        a.pair.swap(0, 1);
                        ui.close()
                    }
                    if ui.button("Reset zoom").clicked() {
                        a.input.dot_zoom = 1.;
                        ui.close()
                    }
                    if ui.button("Show alignment").clicked() {
                        a.next = Some(crate::app::Action::View(Tab::Alignment));
                        ui.close()
                    }
                });
            });
        pinch(ui, &mut scroll, &mut a.input.dot_zoom, 5.);
    });
    if let Some([i, j]) = jump {
        a.tab = Tab::Alignment;
        a.select(x, Modifiers::NONE);
        if y != x {
            a.selection.push(y)
        }
        a.col = i as usize;
        a.mask = vec![i as usize, j as usize];
        a.mask.sort_unstable();
        a.mask.dedup();
        a.range = None;
        a.input.column_anchor = None;
        a.reveal = true;
        a.message(
            format!("Matched X site {} · Y site {}", i + 1, j + 1),
            false,
        )
    }
}
