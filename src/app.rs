#[path = "input.rs"]
mod input;
use eframe::egui::*;
use seaview::{
    Alignment, Result, Row, Site,
    align::{self, Tool},
    formats::{self, Format},
    tree::{self, Node},
    write_file,
};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use std::{
    path::{Path, PathBuf},
    sync::mpsc,
    time::Duration,
};

fn same_path(path: &Path, other: Option<&Path>) -> bool {
    other.is_some_and(|p| {
        p == path || matches!((path.canonicalize(), p.canonicalize()), (Ok(a), Ok(b)) if a == b)
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Alignment,
    Tree,
    Dot,
}
pub use crate::settings::Colors;
use crate::settings::{Preferences, Section, SettingsDialog};
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Organize,
    Append,
    Reverse,
    Complement,
    ReverseComplement,
    ToDna,
    ToRna,
    Ungap,
    CloseTab,
    Settings(Section),
    Helpers,
    Reference,
    SelectAll,
    Duplicate,
    AddConsensus,
    Open,
    NewDocument,
    DeleteRange,
    ToggleKind,
    Save,
    SaveAs,
    Undo,
    Redo,
    Find,
    Copy,
    Add,
    Rename,
    Delete,
    Up,
    Down,
    Trim,
    Protein(usize),
    Stats(bool),
    Concatenate,
    Region(bool, bool),
    Align(Tool),
    View(Tab),
    Gap,
    OtherGap,
    OtherBack,
    Back,
    Scroll(i32),
    Zoom(i8),
    Cycle(i8),
    Jump,
    Again(bool),
    DropRows(usize),
    Typing,
    Replace(u8),
    Quit,
    Example,
    Help,
    ExportSelection,
    Flip,
    TreeUndo,
    TreeRedo,
    Track(usize),
    BuildTree,
    Reorder,
    Embed,
    LoadTree(Option<usize>),
    Graphic(bool),
}
#[derive(Clone)]
struct Snapshot {
    a: Alignment,
    row: usize,
    col: usize,
    selection: Vec<usize>,
    dirty: bool,
}
enum Dialog {
    Inference,
    Report(String),
    Organize(crate::organize::Editor),
    Append,
    Settings(Box<SettingsDialog>),
    Helpers(Option<seaview::helpers::Helper>),
    Document,
    New,
    Edit,
    Help(String, bool),
}
enum Output {
    Report(String),
    Alignment(Alignment),
    Tree(Node, String),
}
type Job = mpsc::Receiver<Result<Output>>;
pub struct App {
    pub a: Alignment,
    pub nucleotide: Option<(Alignment, usize)>,
    pub prefs: Preferences,
    pub reference: Option<usize>,
    pub sites: Vec<Site>,
    pub row: usize,
    pub col: usize,
    pub input: input::State,
    pub selection: Vec<usize>,
    pub mask: Vec<usize>,
    pub range: Option<(usize, usize)>,
    pub name: String,
    pub dirty: bool,
    pub tab: Tab,
    pub scroll: Vec2,
    pub reveal: bool,
    pub query: String,
    pub focus_search: bool,
    pub status: String,
    pub error: bool,
    pub overwrite: bool,
    pub tree: Option<Node>,
    pub view: crate::plots::View,
    pub standalone: bool,
    pub tree_zoom: f32,
    pub tree_dirty: bool,
    pub pair: [usize; 2],
    pub dot_cache: Option<crate::plots::DotCache>,
    pub logo: TextureHandle,
    pub next: Option<Action>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    job: Option<Job>,
    options: crate::build_tree::Options,
    progress: Option<(Arc<AtomicUsize>, usize)>,
    dialog: Option<Dialog>,
    draft_name: String,
    draft_data: String,
    draft_note: String,

    saved: Option<PathBuf>,
    saved_tree: Option<PathBuf>,
    source: Option<PathBuf>,
    pub(crate) anchor: usize,
    pending: Vec<PathBuf>,
    created: Option<Alignment>,
    close_tab: bool,
}

fn find_motif(seq: &[u8], start: usize, query: &str, skip_gaps: bool) -> Option<usize> {
    let upper = seq.get(start..)?.to_ascii_uppercase();
    let text = std::str::from_utf8(&upper).ok()?;
    if !skip_gaps || query.contains('-') || !upper.contains(&b'-') {
        return text.find(query).map(|offset| start + offset);
    }
    let offset = text.replace('-', "").find(query)?;
    upper
        .iter()
        .enumerate()
        .filter(|(_, b)| **b != b'-')
        .nth(offset)
        .map(|(col, _)| start + col)
}

impl App {
    pub fn new(ctx: &Context, path: Option<PathBuf>) -> Self {
        crate::chrome::setup(ctx);
        let image = image::load_from_memory(include_bytes!("../assets/SeaView.png"))
            .unwrap()
            .thumbnail(128, 128)
            .to_rgba8();
        let logo = ctx.load_texture(
            "SeaView",
            ColorImage::from_rgba_unmultiplied([128, 128], &image),
            TextureOptions::LINEAR,
        );
        let (a, _) = formats::parse(include_str!("../examples/example.nxs")).unwrap();
        let loaded = Preferences::load();
        let prefs = loaded.as_ref().copied().unwrap_or_default();
        prefs.theme.apply(ctx);
        let mut app = Self::empty(logo, prefs);
        app.document(a, "example.nxs".into());
        app.col = 9;
        app.message("Example alignment", false);
        if let Err(e) = loaded {
            app.message(format!("Using default settings — {e}"), true);
        }
        if let Some(p) = path
            && let Err(e) = app.load(&p)
        {
            app.message(e, true);
        }
        app
    }
    fn empty(logo: TextureHandle, prefs: Preferences) -> Self {
        Self {
            prefs,
            nucleotide: None,
            reference: None,
            sites: vec![],
            a: Alignment::default(),
            row: 0,
            col: 0,
            input: Default::default(),
            selection: vec![0],
            range: None,
            mask: vec![],
            name: String::new(),
            dirty: false,
            tab: Tab::Alignment,
            scroll: Vec2::ZERO,
            reveal: true,
            query: String::new(),
            focus_search: false,
            status: String::new(),
            error: false,
            overwrite: false,
            tree: None,
            view: Default::default(),
            standalone: false,
            tree_zoom: 1.,
            tree_dirty: false,
            pair: [0, 1],
            dot_cache: None,
            logo,
            next: None,
            undo: vec![],
            redo: vec![],
            job: None,
            options: Default::default(),
            progress: None,
            dialog: None,
            draft_name: String::new(),
            draft_note: String::new(),
            draft_data: String::new(),

            saved: None,
            saved_tree: None,
            source: None,
            anchor: 0,
            pending: vec![],
            created: None,
            close_tab: false,
        }
    }
    fn new_tab(&self) -> Self {
        Self::empty(self.logo.clone(), self.prefs)
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
    pub fn message(&mut self, s: impl Into<String>, error: bool) {
        self.status = s.into();
        self.error = error;
    }
    fn confirm(&self) -> bool {
        if !self.dirty && !self.tree_dirty && !self.busy() {
            return true;
        }
        rfd::MessageDialog::new()
            .set_title("Leave this document?")
            .set_description(format!(
                "Unsaved changes and pending results in {} will be discarded.",
                self.name
            ))
            .set_buttons(rfd::MessageButtons::OkCancel)
            .show()
            == rfd::MessageDialogResult::Ok
    }
    fn load(&mut self, path: &Path) -> Result<()> {
        let doc = formats::open_with_headers(path, self.prefs.full_header)?;
        if !self.confirm() {
            return Ok(());
        }
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        match doc {
            formats::Document::Tree(t) => {
                self.tree = Some(t);
                self.view = Default::default();
                self.name = name;
                self.standalone = true;
                self.selection.clear();
                self.tab = Tab::Tree;
                self.tree_dirty = false;
                self.dirty = false;
                self.undo.clear();
                self.redo.clear();
                self.job = None;
                self.message("Newick tree", false);
            }
            formats::Document::Alignment(a, f) => {
                self.document(a, name);
                self.message(format!("{f:?} alignment"), false);
            }
        }
        self.source = Some(path.to_owned());
        self.saved = None;
        self.saved_tree = None;
        Ok(())
    }
    fn document(&mut self, a: Alignment, name: String) {
        self.a = a;
        self.message("New alignment", false);
        self.nucleotide = None;
        self.name = name;
        self.source = None;
        self.saved = None;
        self.anchor = 0;
        self.row = 0;
        self.col = 0;
        self.selection = vec![0];
        self.options = Default::default();
        self.scroll = Vec2::ZERO;
        self.undo.clear();
        self.redo.clear();
        self.query.clear();
        self.input = Default::default();
        self.job = None;
        self.overwrite = false;
        self.standalone = false;
        self.refresh(false);
    }
    fn refresh(&mut self, dirty: bool) {
        self.reference = None;
        self.sites = self.a.sites_with(self.prefs.consensus);
        self.row = self.row.min(self.a.rows.len() - 1);
        self.col = self.col.min(self.sites.len() - 1);
        self.selection.retain(|&r| r < self.a.rows.len());
        if !self.selection.contains(&self.row) {
            self.selection = vec![self.row];
        }
        self.reveal = true;
        self.dirty = dirty;
        self.anchor = self.row;
        self.range = None;
        self.mask.clear();
        self.input.column_anchor = None;
        self.tree = None;
        self.view = Default::default();
        self.saved_tree = None;
        self.tree_dirty = false;
        self.tab = Tab::Alignment;
        self.dot_cache = None;
        self.pair = [0, 1.min(self.a.rows.len() - 1)];
    }
    fn snapshot(&self) -> Snapshot {
        Snapshot {
            a: self.a.clone(),
            row: self.row,
            col: self.col,
            selection: self.selection.clone(),
            dirty: self.dirty,
        }
    }
    fn discard_tree(&self) -> bool {
        if !self.tree_dirty {
            return true;
        }
        rfd::MessageDialog::new()
            .set_title("Discard tree edits?")
            .set_description(
                "Editing the alignment clears its tree. Save the tree first to keep your edits.",
            )
            .set_buttons(rfd::MessageButtons::OkCancel)
            .show()
            == rfd::MessageDialogResult::Ok
    }
    pub fn change(&mut self, edit: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        if !self.discard_tree() {
            return Err("Edit canceled".into());
        }
        self.apply_edit(edit)
    }
    fn apply_edit(&mut self, edit: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        let prev = self.snapshot();
        if let Err(e) = edit(self) {
            self.a = prev.a;
            self.row = prev.row;
            self.col = prev.col;
            self.selection = prev.selection;
            return Err(e);
        }
        self.a.meta.resize(self.a.width());
        if self.a == prev.a {
            self.col = self.col.min(self.sites.len() - 1);
            self.reveal = true;
            return Ok(());
        }
        self.undo.push(prev);
        let bytes = self
            .a
            .rows
            .iter()
            .map(|r| r.seq.len() + r.name.len() + r.note.len() + 100)
            .sum::<usize>();
        let limit = (128_000_000 / bytes.max(1)).clamp(1, 80);
        self.undo.drain(..self.undo.len().saturating_sub(limit));
        self.redo.clear();
        self.refresh(true);
        self.message("Edited", false);
        Ok(())
    }
    fn restore(&mut self, s: Snapshot) {
        self.a = s.a;
        self.row = s.row;
        self.col = s.col;
        self.selection = s.selection;
        self.refresh(s.dirty);
    }
    fn history(&mut self, undo: bool) {
        if !(if undo {
            self.can_undo()
        } else {
            self.can_redo()
        }) || !self.discard_tree()
        {
            return;
        }
        let prev = if undo {
            self.undo.pop()
        } else {
            self.redo.pop()
        };
        if let Some(s) = prev {
            let current = self.snapshot();
            if undo {
                self.redo.push(current)
            } else {
                self.undo.push(current)
            }
            self.restore(s);
            self.message(if undo { "Undo" } else { "Redo" }, false);
        }
    }
    pub fn select(&mut self, i: usize, mods: Modifiers) {
        if !mods.shift {
            self.anchor = i;
        }
        if mods.shift {
            self.selection = (i.min(self.anchor)..=i.max(self.anchor)).collect();
        } else if mods.command {
            if self.selection.contains(&i) && self.selection.len() > 1 {
                self.selection.retain(|&x| x != i);
                self.row = self.selection[0];
                return;
            }
            if !self.selection.contains(&i) {
                self.selection.push(i);
            }
        } else {
            self.selection = vec![i]
        }
        self.row = i;
    }
    pub fn marked(&self) -> Vec<usize> {
        if let Some((lo, hi)) = self.range {
            (lo..=hi).collect()
        } else {
            self.mask.clone()
        }
    }
    fn ordered_selection(&self) -> Vec<usize> {
        let mut rows = self.selection.clone();
        rows.sort_unstable();
        rows
    }
    fn subset(&self) -> Alignment {
        self.a
            .select_data(&self.ordered_selection(), &self.marked())
    }
    fn insert_row(&mut self, r: Row) {
        let mut order: Vec<_> = (0..self.a.rows.len()).map(Some).collect();
        order.insert(self.row, None);
        seaview::metadata::remap(&mut self.a.meta.groups, &order);
        self.a.rows.insert(self.row, r);
    }
    pub fn search(&mut self) {
        self.search_direction(false)
    }
    pub fn search_direction(&mut self, backward: bool) {
        let q = self.query.trim().to_ascii_uppercase();
        if q.is_empty() {
            return;
        }
        if let Some(n) = q
            .strip_prefix('#')
            .and_then(|s| s.parse::<usize>().ok())
            .filter(|n| (1..=self.sites.len()).contains(n))
        {
            self.col = n - 1;
            self.reveal = true;
            self.message(format!("Site {n}"), false);
            return;
        }
        let len = self.a.rows.len();
        for off in 0..=len {
            let i = if backward {
                (self.row + len - off) % len
            } else {
                (self.row + off) % len
            };
            let r = &self.a.rows[i];
            let start = if off == 0 {
                (self.col + 1).min(r.seq.len())
            } else {
                0
            };
            let found = if backward {
                let end = if off == 0 { self.col } else { r.seq.len() };
                input::previous(&r.seq, end, &q, self.prefs.ignore_gaps)
            } else {
                find_motif(&r.seq, start, &q, self.prefs.ignore_gaps)
            }
            .or_else(|| (off > 0 && r.name.to_ascii_uppercase().contains(&q)).then_some(0));
            if let Some(j) = found {
                self.select(i, Modifiers::NONE);
                self.col = j;
                self.reveal = true;
                self.message(format!("Match at site {}", j + 1), false);
                return;
            }
        }
        self.message("No matches", true);
    }
    fn document_path(&self) -> Option<&Path> {
        let saved = if self.standalone {
            &self.saved_tree
        } else {
            &self.saved
        };
        saved.as_deref().or(self.source.as_deref())
    }
    fn check_destination(&self, path: &Path, subset: bool) -> Result<bool> {
        let source = same_path(path, self.source.as_deref());
        let tree = self.tab == Tab::Tree;
        if !self.standalone
            && (tree || subset || self.nucleotide.is_some())
            && (source || same_path(path, self.saved.as_deref()))
        {
            return Err("Choose a separate file to keep the full alignment intact.".into());
        }
        if !tree && same_path(path, self.saved_tree.as_deref()) {
            return Err("Choose a separate file to keep the saved tree intact.".into());
        }
        Ok(source)
    }
    fn save(&mut self, subset: bool, choose: bool) -> Result<()> {
        let tree = self.tab == Tab::Tree;
        let preview = !tree && self.nucleotide.is_some();
        let previous = if tree { &self.saved_tree } else { &self.saved };
        let needs_format = !tree
            && previous
                .as_ref()
                .and_then(|p| p.extension()?.to_str())
                .and_then(|ext| Format::by_ext(ext).ok())
                .is_some_and(|fmt| fmt.loses_annotations(&self.a, self.prefs.full_header));
        let choose = choose || preview || subset || needs_format;
        let path = if !choose && let Some(path) = previous {
            path.clone()
        } else {
            let stem = Path::new(&self.name)
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy();
            let ext = if tree {
                "nwk"
            } else if subset
                && (self.prefs.full_header
                    || self
                        .selection
                        .iter()
                        .all(|&i| !self.a.rows[i].name.contains(char::is_whitespace)))
            {
                "fasta"
            } else {
                self.prefs.default_ext(&self.a)
            };
            let filename = format!(
                "{stem}-{}.{ext}",
                if subset { "selection" } else { "export" }
            );
            let mut dialog = rfd::FileDialog::new().set_file_name(filename);
            if let Some(dir) = self.document_path().and_then(Path::parent) {
                dialog = dialog.set_directory(dir);
            }
            dialog = if tree {
                dialog.add_filter("Newick", &["nwk", "tre", "newick"])
            } else {
                dialog.add_filter(
                    "Alignment — choose format by extension",
                    &["nxs", "nex", "fasta", "fa", "phy", "aln", "mase", "msf"],
                )
            };
            let Some(path) = dialog.save_file() else {
                return Ok(());
            };
            if self.check_destination(&path, subset)? {
                let warning = "Saving replaces the source. Compression and format-specific metadata may be lost.";
                let answer = rfd::MessageDialog::new()
                    .set_title("Replace original?")
                    .set_description(warning)
                    .set_buttons(rfd::MessageButtons::OkCancel)
                    .show();
                if answer != rfd::MessageDialogResult::Ok {
                    return Ok(());
                }
            }
            path
        };
        let mut export = subset || preview;
        let text = if tree {
            self.tree.as_ref().ok_or("No tree")?.newick()
        } else {
            let fmt = Format::by_ext(path.extension().and_then(|s| s.to_str()).unwrap_or(""))?;
            let selected;
            let data = if subset {
                selected = self.subset();
                &selected
            } else {
                &self.a
            };
            if fmt.loses_annotations(data, self.prefs.full_header) {
                if !export {
                    self.check_destination(&path, true)?;
                }
                export = true;
                if rfd::MessageDialog::new()
                    .set_title("Export a copy without all annotations?")
                    .set_description("This format cannot preserve all notes or document data. Choose NEXUS for a full save. Exporting a copy leaves unsaved changes open.")
                    .set_buttons(rfd::MessageButtons::OkCancel)
                    .show() != rfd::MessageDialogResult::Ok
                {
                    return Ok(());
                }
            }
            formats::encode_with_headers(data, fmt, self.prefs.full_header)?
        };
        write_file(&path, &text)?;
        self.record_save(path, export);
        Ok(())
    }
    fn record_save(&mut self, path: PathBuf, export: bool) {
        let filename = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if export {
            self.message(format!("Exported copy to {filename}"), false);
            return;
        }
        if self.tab == Tab::Tree {
            for (_, dirty) in self.view.undo.iter_mut().chain(&mut self.view.redo) {
                *dirty = true
            }
            self.saved_tree = Some(path);
            self.tree_dirty = false;
            if self.standalone {
                self.name.clone_from(&filename);
            }
        } else {
            self.saved = Some(path);
            self.name.clone_from(&filename);
            self.dirty = false;
            for s in self.undo.iter_mut().chain(&mut self.redo) {
                s.dirty = true;
            }
        }
        self.message(format!("Saved {filename}"), false);
    }
    pub fn progress(&mut self, ui: &mut Ui) {
        if let Some((progress, total)) = &self.progress {
            let current = progress.load(Ordering::Relaxed);
            if current == usize::MAX {
                ui.label("Stopping after this replicate…");
            } else {
                ui.label(format!("{current} / {total}"));
                if ui.small_button("Cancel").clicked() {
                    progress.store(usize::MAX, Ordering::Relaxed)
                }
            }
        }
    }
    fn build_tree(&mut self, ctx: &Context) {
        if !self.discard_tree() {
            return;
        }
        let cfg = self.options.cfg;
        let rows = if self.options.rows {
            self.ordered_selection()
        } else {
            (0..self.a.rows.len()).collect()
        };
        let sites = if self.options.sites {
            self.marked()
        } else {
            vec![]
        };
        let a = self.a.select_data(&rows, &sites);
        let progress = Arc::new(AtomicUsize::new(0));
        if cfg.replicates > 0 {
            self.progress = Some((progress.clone(), cfg.replicates))
        }
        self.start(ctx, format!("Building {}…", cfg.title()), move || {
            let t = seaview::inference::infer_with(&a, cfg, |i| {
                progress
                    .compare_exchange(i.saturating_sub(1), i, Ordering::Relaxed, Ordering::Relaxed)
                    .is_ok()
            })?;
            if progress.load(Ordering::Relaxed) == usize::MAX {
                return Err("Analysis canceled".into());
            }
            Ok(Output::Tree(t, cfg.title()))
        })
    }
    fn start(
        &mut self,
        ctx: &Context,
        message: String,
        job: impl FnOnce() -> Result<Output> + Send + 'static,
    ) {
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        let ctx = ctx.clone();
        self.message(message, false);
        std::thread::spawn(move || {
            let _ = tx.send(job());
            ctx.request_repaint()
        });
    }
    fn poll(&mut self, ctx: &Context) {
        let Some(job) = &self.job else { return };
        let result = match job.try_recv() {
            Ok(out) => out,
            Err(mpsc::TryRecvError::Disconnected) => Err("Worker stopped".into()),
            Err(_) => {
                ctx.request_repaint_after(Duration::from_millis(200));
                return;
            }
        };
        self.job = None;
        self.progress = None;
        match result {
            Ok(Output::Report(text)) => {
                self.dialog = Some(Dialog::Report(text));
                self.message("Statistics ready", false)
            }
            Ok(Output::Tree(t, title)) => {
                self.tree_dirty = false;
                self.saved_tree = None;
                self.tree = Some(t);
                self.view = Default::default();
                self.tab = Tab::Tree;
                self.message(title, false);
            }
            Ok(Output::Alignment(a)) => {
                // The user confirms before launch. Keep the tree on failure or an unchanged result.
                if let Err(e) = self.apply_edit(|s| {
                    s.a = a;
                    Ok(())
                }) {
                    self.message(e, true)
                } else {
                    self.message("Alignment complete", false);
                }
            }
            Err(e) => self.message(e, true),
        }
    }
    fn act(&mut self, ctx: &Context, action: Action) -> Result<()> {
        use Action::*;
        let action = match (self.tab, action) {
            (Tab::Tree, Undo) => TreeUndo,
            (Tab::Tree, Redo) => TreeRedo,
            _ => action,
        };
        if matches!(action, CloseTab) {
            self.close_tab = true;
            return Ok(());
        }
        if self.busy() && !matches!(action, Quit | Open | Cycle(_)) {
            return Ok(());
        }
        let count = std::mem::take(&mut self.input.count).max(1);
        match action {
            Helpers => {
                self.dialog = Some(Dialog::Helpers(None));
                return Ok(());
            }
            Cycle(direction) => {
                self.input.cycle = direction;
                return Ok(());
            }
            Zoom(delta) => {
                let z = match self.tab {
                    Tab::Tree => &mut self.tree_zoom,
                    Tab::Alignment => &mut self.prefs.zoom,
                    Tab::Dot => &mut self.input.dot_zoom,
                };
                *z = if delta == 0 {
                    1.
                } else {
                    (*z + delta as f32 * 0.1).clamp(0.6, if self.tab == Tab::Dot { 5. } else { 2. })
                };
                self.reveal = true;
                return Ok(());
            }
            Scroll(step) if self.tab == Tab::Alignment => {
                self.scroll.x = (self.scroll.x
                    + step as f32 * count as f32 * (self.prefs.zoom * 17.).round())
                .max(0.);
                self.reveal = false;
                return Ok(());
            }
            Jump | Again(_) | Find if self.tab == Tab::Alignment => {
                if action == Jump {
                    self.query = "#".into()
                }
                if let Again(backward) = action
                    && !self.query.trim().is_empty()
                {
                    self.search_direction(backward)
                } else {
                    self.focus_search = true
                }
                return Ok(());
            }
            _ => (),
        }
        if self.standalone
            && !matches!(
                action,
                Quit | Save
                    | SaveAs
                    | Open
                    | NewDocument
                    | Example
                    | Help
                    | Flip
                    | TreeUndo
                    | TreeRedo
                    | Graphic(_)
                    | Settings(_)
            )
        {
            return Ok(());
        }
        if self.tab == Tab::Alignment
            && (self.reference.is_some() || self.nucleotide.is_some())
            && !matches!(
                action,
                Quit | Open
                    | NewDocument
                    | Save
                    | SaveAs
                    | Example
                    | Find
                    | Copy
                    | ExportSelection
                    | Help
                    | Settings(_)
                    | View(_)
                    | LoadTree(_)
                    | BuildTree
                    | Reference
                    | Stats(_)
                    | Protein(_)
                    | SelectAll
            )
        {
            return Err("This view is read-only. Return to the alignment to edit.".into());
        }
        match action {
            Settings(section) => {
                self.dialog = Some(Dialog::Settings(Box::new(SettingsDialog::new(
                    self.prefs,
                    section,
                    &self.a,
                    &self.selection,
                    self.col,
                ))))
            }
            Quit => {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Help => self.dialog = Some(Dialog::Help(String::new(), true)),
            NewDocument => {
                self.error = false;
                self.draft_data.clear();
                self.dialog = Some(Dialog::Document);
            }
            Open => {
                let mut dialog = rfd::FileDialog::new().set_title("Open an alignment or tree");
                if let Some(dir) = self.document_path().and_then(Path::parent) {
                    dialog = dialog.set_directory(dir);
                }
                if let Some(p) = dialog.pick_files() {
                    self.pending.extend(p);
                }
            }
            Example => {
                if self.confirm() {
                    self.document(
                        formats::parse(include_str!("../examples/example.nxs"))?.0,
                        "example.nxs".into(),
                    );
                    self.message("Example alignment", false);
                }
            }
            Save | SaveAs => self.save(false, matches!(action, SaveAs))?,
            ExportSelection => self.save(true, true)?,
            BuildTree => self.dialog = Some(Dialog::Inference),
            LoadTree(which) => {
                if !self.discard_tree() {
                    return Ok(());
                }
                let tree = if let Some(i) = which {
                    tree::parse(&self.a.meta.trees[i].1)?
                } else {
                    let Some(path) = rfd::FileDialog::new()
                        .set_title("Link a Newick tree")
                        .pick_file()
                    else {
                        return Ok(());
                    };
                    let formats::Document::Tree(t) = formats::open(&path)? else {
                        return Err("Choose a Newick file".into());
                    };
                    t
                };
                self.tree = Some(tree);
                self.view = Default::default();
                self.saved_tree = None;
                self.tree_dirty = false;
                self.tab = Tab::Tree;
                self.message("Linked tree", false);
            }
            View(Tab::Tree) if self.tree.is_none() && !self.a.meta.trees.is_empty() => {
                return self.act(ctx, LoadTree(Some(0)));
            }
            View(Tab::Tree) if self.tree.is_none() => {
                let a = self.a.clone();
                self.start(ctx, "Building tree…".into(), move || {
                    tree::join(&a)
                        .map(|t| Output::Tree(t, "Neighbor joining · observed distance".into()))
                })
            }
            View(t) => {
                self.tab = t;
                self.message(
                    match t {
                        Tab::Alignment => "Alignment",
                        Tab::Tree => "Tree",
                        Tab::Dot => "Exact matches",
                    },
                    false,
                );
                if t == Tab::Dot && self.selection.len() >= 2 {
                    self.pair = [self.selection[0], self.selection[1]];
                }
            }
            Graphic(pdf) => crate::plots::export(self, pdf)?,
            TreeUndo | TreeRedo => {
                let (from, to) = if action == TreeUndo {
                    (&mut self.view.undo, &mut self.view.redo)
                } else {
                    (&mut self.view.redo, &mut self.view.undo)
                };
                if let Some(tree) = &mut self.tree
                    && let Some((saved, dirty)) = from.pop()
                {
                    to.push((std::mem::replace(tree, saved), self.tree_dirty));
                    self.tree_dirty = dirty;
                    self.view.focus.clear();
                    self.message(
                        if action == TreeUndo {
                            "Undo tree edit"
                        } else {
                            "Redo tree edit"
                        },
                        false,
                    );
                }
            }
            Reorder | Embed => {
                if self.nucleotide.is_some() || self.reference.is_some() {
                    return Err("Return to the editable alignment first".into());
                }
                let tree = self.tree.clone().ok_or("No tree")?;
                let dirty = std::mem::take(&mut self.tree_dirty);
                let saved = self.saved_tree.take();
                let view = std::mem::take(&mut self.view);
                let result = self.change(|s| {
                    if matches!(action, Embed) {
                        let name = s.a.meta.trees.len() + 1;
                        s.a.meta
                            .add_tree(format!("Tree {name}"), tree.newick().trim().into())
                    } else {
                        let order = s.a.tree_order(&tree)?;
                        s.selection = order
                            .iter()
                            .enumerate()
                            .filter_map(|(j, i)| s.selection.contains(i).then_some(j))
                            .collect();
                        s.row = order.iter().position(|&x| x == s.row).unwrap();
                        s.a = s.a.select_data(&order, &[]);
                    }
                    Ok(())
                });
                self.tree = Some(tree);
                self.tree_dirty = dirty && (result.is_err() || !matches!(action, Embed));
                self.saved_tree = saved;
                self.view = view;
                result?;
                self.tab = Tab::Alignment;
            }
            Flip => {
                if let Some(n) = &mut self.tree {
                    self.view.record(n.clone(), self.tree_dirty);
                    self.view.focus.clear();
                    n.flip(&[]);
                    self.tree_dirty = true;
                }
            }
            _ if self.tab != Tab::Alignment => {
                return Err("Switch to the alignment to use this command".into());
            }
            Track(index) => {
                if let Some((name, text)) = self.a.meta.tracks.iter().nth(index) {
                    self.dialog =
                        Some(Dialog::Organize(crate::organize::Editor::track(name, text)));
                }
            }
            Organize => self.dialog = Some(Dialog::Organize(crate::organize::Editor::new(self))),
            Append => {
                self.error = false;
                self.draft_data.clear();
                self.dialog = Some(Dialog::Append)
            }
            Reference => {
                if self.reference.take().is_some() {
                    self.message("Reference view off", false);
                } else {
                    if self.selection.len() != 1 {
                        return Err("Select one row as the reference".into());
                    }
                    self.reference = Some(self.row);
                    self.overwrite = false;
                    self.message(format!("Reference — {}", self.a.rows[self.row].name), false);
                }
            }
            SelectAll => {
                self.selection = (0..self.a.rows.len()).collect();
            }
            Undo | Redo => self.history(matches!(action, Undo)),
            Typing => self.overwrite = !self.overwrite,
            Copy => {
                ctx.copy_text(formats::encode_with_headers(
                    &self.subset(),
                    Format::Fasta,
                    self.prefs.full_header,
                )?);
                self.message("Copied FASTA", false);
            }
            Add | Rename => {
                self.error = false;
                let r = &self.a.rows[self.row];
                if matches!(action, Add) {
                    self.draft_name.clear();
                    self.draft_note.clear();
                    self.draft_data.clear();
                    self.dialog = Some(Dialog::New);
                } else {
                    self.draft_name = r.name.clone();
                    self.draft_note = r.note.clone();
                    self.draft_data = r.text().into();
                    self.dialog = Some(Dialog::Edit);
                }
            }
            Stats(selected) => {
                let a = if selected {
                    self.subset()
                } else {
                    self.a.clone()
                };
                self.start(ctx, "Computing statistics…".into(), move || {
                    Ok(Output::Report(a.report()))
                })
            }
            Concatenate => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Concatenate by exact sequence name")
                    .pick_file()
                {
                    let formats::Document::Alignment(other, _) =
                        formats::open_with_headers(&path, self.prefs.full_header)?
                    else {
                        return Err("Choose an alignment".into());
                    };
                    if !other.meta.extra.is_empty() {
                        let answer=rfd::MessageDialog::new()
                            .set_title("Merge alignment data?")
                            .set_description("Custom NEXUS blocks and comments from the second file will be omitted.")
                            .set_buttons(rfd::MessageButtons::OkCancel)
                            .show();
                        if answer != rfd::MessageDialogResult::Ok {
                            return Ok(());
                        }
                    }
                    self.change(|s| {
                        s.a.concatenate(
                            other,
                            &path.file_stem().unwrap_or_default().to_string_lossy(),
                        )
                    })?
                }
            }
            Protein(frame) => {
                if !self.discard_tree() {
                    return Ok(());
                }
                if let Some((dna, f)) = self.nucleotide.take() {
                    self.a = dna;
                    self.col = self.col * 3 + f
                } else {
                    let aa = self.a.translated(frame)?;
                    self.nucleotide = Some((std::mem::replace(&mut self.a, aa), frame));
                    self.col = self.col.saturating_sub(frame) / 3;
                }
                self.overwrite = false;
                self.refresh(self.dirty);
                self.message(
                    if self.nucleotide.is_some() {
                        "Protein preview · read only"
                    } else {
                        "Nucleotide alignment"
                    },
                    false,
                )
            }
            Align(t) => {
                if self.needs_aligner(t) || !self.discard_tree() {
                    return Ok(());
                }
                let a = self.a.clone();
                self.start(ctx, format!("Running {}…", t.name()), move || {
                    align::run(a, t).map(Output::Alignment)
                })
            }
            Region(selected, profile) => {
                let rows = if selected {
                    self.ordered_selection()
                } else {
                    vec![]
                };
                let sites = self.marked();
                let t = if profile {
                    Tool::Clustal
                } else {
                    self.prefs.aligner
                };
                if self.needs_aligner(t) || !self.discard_tree() {
                    return Ok(());
                }
                let a = self.a.clone();
                self.start(ctx, format!("Running {}…", t.name()), move || {
                    align::region(a, t, &rows, &sites, profile).map(Output::Alignment)
                })
            }
            _ => self.change(|s| {
                let i = s.row;
                let j = s.col;
                match action {
                    Duplicate => {
                        let mut row = s.a.rows[i].clone();
                        row.name = s.a.unique_name(&format!("D_{}", row.name));
                        s.row = i + 1;
                        s.insert_row(row);
                        s.selection = vec![s.row];
                    }
                    AddConsensus => {
                        let row = s.a.consensus_row(&s.selection, s.prefs.consensus);
                        s.row = s.selection.iter().max().unwrap() + 1;
                        s.insert_row(row);
                        s.selection = vec![s.row];
                    }
                    Gap | Back | OtherGap | OtherBack => {
                        let others;
                        let targets = if matches!(action, OtherGap | OtherBack) {
                            others = (0..s.a.rows.len())
                                .filter(|x| !s.selection.contains(x))
                                .collect::<Vec<_>>();
                            if others.is_empty() {
                                return Err("All rows are selected".into());
                            }
                            &others
                        } else {
                            &s.selection
                        };
                        if matches!(action, Gap | OtherGap) {
                            s.a.insert_gaps(targets, j, count);
                            s.col += count;
                        } else {
                            s.a.remove_gaps(targets, j, count)?;
                            s.col -= count;
                        }
                    }
                    Replace(b) => {
                        for &i in &s.selection {
                            let row = &mut s.a.rows[i];
                            if row.seq.len() < j + count {
                                row.seq.resize(j + count, b'-')
                            }
                            row.seq[j..j + count].fill(b);
                        }
                        s.col += count;
                    }
                    Trim => s.a.strip_empty()?,
                    ToggleKind => s.a.protein = !s.a.protein,
                    DeleteRange => {
                        let v = s.marked();
                        if v.is_empty() || v.len() == s.sites.len() {
                            return Err("Mark some but not all columns".into());
                        }
                        let keep: Vec<_> = (0..s.sites.len())
                            .filter(|j| v.binary_search(j).is_err())
                            .map(Some)
                            .collect();
                        s.a.meta.columns(&keep);
                        for r in &mut s.a.rows {
                            let mut k = 0;
                            r.seq.retain(|_| {
                                k += 1;
                                v.binary_search(&(k - 1)).is_err()
                            });
                            if r.seq.is_empty() {
                                r.seq.push(b'-')
                            }
                        }
                        s.col = v[0];
                    }
                    Reverse | Complement | ReverseComplement | ToRna | ToDna | Ungap => {
                        crate::organize::transform(s, action)?
                    }
                    Up | Down | DropRows(_) => s.move_rows(action),
                    Delete => {
                        if s.selection.len() == s.a.rows.len() {
                            return Err("Keep at least one sequence".into());
                        }
                        s.selection.sort_unstable();
                        seaview::metadata::remap(
                            &mut s.a.meta.groups,
                            &(0..s.a.rows.len())
                                .filter(|x| s.selection.binary_search(x).is_err())
                                .map(Some)
                                .collect::<Vec<_>>(),
                        );
                        for &idx in s.selection.iter().rev() {
                            s.a.rows.remove(idx);
                        }
                        s.selection.clear();
                    }
                    _ => unreachable!(),
                }
                Ok(())
            })?,
        }
        Ok(())
    }
    fn append_rows(&mut self, a: Alignment) -> Result<()> {
        if a.meta != Default::default() {
            self.created = Some(a);
            return Ok(());
        }
        if a.protein != self.a.protein {
            return Err(
                "The sequence types differ. Use New from text to open a separate document.".into(),
            );
        }
        self.change(|s| {
            s.selection.clear();
            for mut r in a.rows {
                r.name = s.a.unique_name(&r.name);
                s.selection.push(s.a.rows.len());
                s.a.rows.push(r);
            }
            s.row = s.selection[0];
            Ok(())
        })
    }
    fn paste(&mut self, text: &str) -> Result<()> {
        if self.reference.is_some() || self.nucleotide.is_some() {
            return Err("Exit the read-only view to paste".into());
        }
        let (a, _) = formats::parse_with_headers(text, self.prefs.full_header)?;
        let n = a.rows.len();
        self.append_rows(a)?;
        if self.created.is_none() {
            self.message(format!("Pasted {n} rows"), false);
        }
        Ok(())
    }
    fn needs_aligner(&mut self, t: Tool) -> bool {
        let helper = seaview::helpers::Helper::Aligner(t);
        if helper.find().is_some() {
            return false;
        }
        self.dialog = Some(Dialog::Helpers(Some(helper)));
        true
    }
    fn modal(&mut self, ctx: &Context) {
        if let Some(Dialog::Helpers(requested)) = self.dialog {
            if crate::helper_apps::show(ctx, requested) {
                self.dialog = None
            }
            return;
        }
        if matches!(self.dialog, Some(Dialog::Inference)) {
            let marked = self.range.map_or(self.mask.len(), |(lo, hi)| hi - lo + 1);
            if let Some(run) = self.options.show(
                ctx,
                self.a.protein,
                self.a.rows.len(),
                self.selection.len(),
                marked,
            ) {
                self.dialog = None;
                if run {
                    self.build_tree(ctx)
                }
            }
            return;
        }
        if let Some(Dialog::Report(text)) = &self.dialog {
            let mut close = false;
            let mut error = None;
            let modal = Modal::new("stats".into()).show(ctx, |ui| {
                ui.heading("Alignment statistics");
                ui.label(
                    "Comparisons use unambiguous residues. Gaps and missing calls are excluded.",
                );
                ScrollArea::both()
                    .max_height(ctx.screen_rect().height() * 0.58)
                    .max_width(700.)
                    .show(ui, |ui| {
                        ui.add(Label::new(RichText::new(text).monospace()).extend());
                    });
                ui.horizontal(|ui| {
                    if ui.button("Copy table").clicked() {
                        ctx.copy_text(text.clone())
                    }
                    if ui.button("Save TSV…").clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .set_file_name("statistics.tsv")
                            .save_file()
                    {
                        error = write_file(&path, text).err()
                    }
                    close = ui.button("Done").clicked()
                });
            });
            if let Some(e) = error {
                self.message(e, true)
            }
            if close || modal.should_close() {
                self.dialog = None
            }
            return;
        }
        if matches!(self.dialog, Some(Dialog::Organize(_)))
            && let Some(Dialog::Organize(mut editor)) = self.dialog.take()
        {
            if !crate::organize::show(ctx, self, &mut editor) {
                self.dialog = Some(Dialog::Organize(editor))
            }
            return;
        }
        if let Some(Dialog::Settings(dialog)) = &mut self.dialog {
            if let Some(choice) = dialog.show(ctx) {
                self.dialog = None;
                if let Some(prefs) = choice {
                    if self.prefs.consensus != prefs.consensus {
                        self.sites = self.a.sites_with(prefs.consensus);
                    }
                    self.prefs = prefs;
                    self.prefs.theme.apply(ctx);
                    self.reveal = true;
                    self.message("Settings applied", false);
                }
                ctx.request_repaint();
            }
            return;
        }
        if let Some(Dialog::Help(q, focus)) = &mut self.dialog {
            if self.prefs.keys.reference(ctx, q, std::mem::take(focus)) {
                self.dialog = None
            }
            return;
        }
        let Some(d) = &self.dialog else { return };
        let new = matches!(d, Dialog::New);
        let append = matches!(d, Dialog::Append);
        let document = matches!(d, Dialog::Document) || append;
        let mut apply = false;
        let mut close = false;
        let frame = Frame::popup(&ctx.style())
            .inner_margin(20.)
            .corner_radius(14.);
        let response = Modal::new("editor".into()).frame(frame).show(ctx, |ui| {
            ui.set_width(440.);
            ui.spacing_mut().item_spacing.y = 10.;
            if document {
                ui.heading(if append {
                    "Append sequences"
                } else {
                    "New alignment"
                });
                ui.label("Paste FASTA or another supported alignment format.");
            } else {
                ui.heading(if new { "Add sequence" } else { "Edit sequence" });
                ui.label("Name");
                ui.add(TextEdit::singleline(&mut self.draft_name).desired_width(f32::INFINITY));
                ui.label("Notes");
                ui.add(
                    TextEdit::multiline(&mut self.draft_note)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY),
                );
                ui.label("Sequence");
            }
            ScrollArea::vertical().max_height(180.).show(ui, |ui| {
                ui.add(
                    TextEdit::multiline(&mut self.draft_data)
                        .desired_width(430.)
                        .desired_rows(8)
                        .font(TextStyle::Monospace),
                );
            });
            if self.error {
                ui.colored_label(Color32::from_rgb(220, 90, 70), &self.status);
            }
            ui.with_layout(
                Layout::right_to_left(eframe::egui::Align::Center).with_main_wrap(true),
                |ui| {
                    let label = if append {
                        "Append"
                    } else if document {
                        "Create"
                    } else {
                        "Apply"
                    };
                    let button = Button::new(RichText::new(label).color(Color32::WHITE))
                        .fill(Color32::from_rgb(16, 108, 234));
                    apply = ui.add(button).clicked();
                    close = ui.button("Cancel").clicked();
                },
            );
        });
        if apply && document {
            match formats::parse_with_headers(&self.draft_data, self.prefs.full_header) {
                Ok((a, _)) if append => match self.append_rows(a) {
                    Ok(()) => close = true,
                    Err(e) => self.message(e, true),
                },
                Ok((a, _)) => {
                    self.created = Some(a);
                    close = true
                }
                Err(e) => self.message(e, true),
            }
        } else if apply {
            let result = self.change(|s| {
                let mut r = Row::new(&s.draft_name);
                r.note = s.draft_note.trim().into();
                r.push(&s.draft_data)?;
                if r.name.is_empty() || r.seq.is_empty() {
                    return Err("Enter a name and sequence".into());
                }
                if s.a
                    .rows
                    .iter()
                    .enumerate()
                    .any(|(i, x)| (new || i != s.row) && x.name == r.name)
                {
                    return Err("Choose a unique name".into());
                }
                if new {
                    s.row = s.a.rows.len();
                    s.a.rows.push(r);
                } else {
                    let old = &s.a.rows[s.row].name;
                    if old != &r.name {
                        let rename =
                            std::collections::BTreeMap::from([(old.clone(), r.name.clone())]);
                        for (_, raw) in &mut s.a.meta.trees {
                            if let Ok(mut t) = tree::parse(raw) {
                                t.rename_leaves(&rename);
                                *raw = t.newick().trim().into()
                            }
                        }
                    }
                    s.a.rows[s.row] = r;
                }
                s.selection = vec![s.row];
                Ok(())
            });
            match result {
                Ok(()) => close = true,
                Err(e) => self.message(e, true),
            }
        }
        if close || response.should_close() {
            self.dialog = None;
        }
    }
}
impl App {
    fn draw(&mut self, ctx: &Context, menu_action: Option<Action>) {
        if menu_action == Some(Action::Quit) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        if matches!(menu_action, Some(Action::Undo | Action::Redo)) && ctx.wants_keyboard_input() {
            // AppKit can consume the key equivalent before the focused text editor sees it.
            ctx.input_mut(|i| {
                if !i.key_pressed(Key::Z) {
                    i.events.push(Event::Key {
                        key: Key::Z,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Modifiers {
                            command: true,
                            shift: menu_action == Some(Action::Redo),
                            ..Default::default()
                        },
                    });
                }
            });
        }
        if self.dialog.is_none() {
            self.pending.extend(ctx.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .filter_map(|f| f.path.clone())
                    .collect::<Vec<_>>()
            }));
            match menu_action {
                Some(Action::Undo | Action::Redo) if ctx.wants_keyboard_input() => (),
                Some(Action::Find) if self.tab == Tab::Alignment => self.focus_search = true,
                action => self.next = action,
            }
            self.keyboard(ctx);
        } else if let (Some(Dialog::Settings(dialog)), Some(action)) =
            (&mut self.dialog, menu_action)
        {
            dialog.keys.menu_action(action);
        }
        crate::chrome::show(ctx, self);
        if let Some(action) = self.next.take() {
            if let Err(e) = self.act(ctx, action) {
                self.message(e, true);
            }
            ctx.request_repaint();
        }
        self.modal(ctx);
    }
}

pub struct Workspace {
    tabs: Vec<App>,
    active: usize,
    closing: bool,
    #[cfg(target_os = "macos")]
    menu: Option<crate::mac::MenuBar>,
}
impl Workspace {
    pub fn new(ctx: &Context, paths: Vec<PathBuf>) -> Self {
        let mut ws = Self {
            tabs: vec![App::new(ctx, None)],
            active: 0,
            closing: false,
            #[cfg(target_os = "macos")]
            menu: (!cfg!(test)).then(|| crate::mac::MenuBar::new(ctx)),
        };
        for p in paths {
            ws.open(p)
        }
        ws
    }
    fn open(&mut self, path: PathBuf) {
        if let Some(i) = self
            .tabs
            .iter()
            .position(|a| same_path(&path, a.document_path()))
        {
            self.active = i;
            return;
        }
        let mut doc = self.tabs[self.active].new_tab();
        match doc.load(&path) {
            Err(e) => self.tabs[self.active].message(e, true),
            Ok(()) => {
                let first = &self.tabs[0];
                if self.tabs.len() == 1
                    && first.name == "example.nxs"
                    && first.document_path().is_none()
                    && !first.dirty
                    && !first.tree_dirty
                    && !first.busy()
                    && first.undo.is_empty()
                    && first.redo.is_empty()
                {
                    self.tabs[0] = doc
                } else {
                    self.active = self.tabs.len();
                    self.tabs.push(doc)
                }
            }
        }
    }
}
impl Drop for Workspace {
    fn drop(&mut self) {
        for a in &self.tabs {
            if let Some((progress, _)) = &a.progress {
                progress.store(usize::MAX, Ordering::Relaxed)
            }
        }
    }
}
impl eframe::App for Workspace {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.closing {
            self.closing = self.tabs.iter().all(App::confirm);
            if !self.closing {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose)
            }
        }
        for doc in &mut self.tabs {
            doc.poll(ctx)
        }
        let mut close = None;
        if self.tabs.len() > 1 {
            TopBottomPanel::top("documents").show(ctx, |ui| {
                ScrollArea::horizontal().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (i, a) in self.tabs.iter().enumerate() {
                            let tab = ui
                                .selectable_label(
                                    i == self.active,
                                    format!(
                                        "{}{}",
                                        if a.dirty || a.tree_dirty { "• " } else { "" },
                                        a.name
                                    ),
                                )
                                .on_hover_text(
                                    a.document_path()
                                        .unwrap_or(Path::new(&a.name))
                                        .display()
                                        .to_string(),
                                );
                            if tab.clicked() {
                                self.active = i
                            }
                            tab.context_menu(|ui| {
                                if ui.button("Switch to document").clicked() {
                                    self.active = i;
                                    ui.close()
                                }
                                if ui.button("Close document").clicked() {
                                    close = Some(i);
                                    ui.close()
                                }
                            });
                            if tab.middle_clicked()
                                || ui
                                    .small_button("×")
                                    .on_hover_text("Close document")
                                    .clicked()
                            {
                                close = Some(i)
                            }
                            ui.separator();
                        }
                    });
                });
            });
        }
        #[cfg(target_os = "macos")]
        let action = self.menu.as_ref().and_then(crate::mac::MenuBar::action);
        #[cfg(not(target_os = "macos"))]
        let action = None;
        let a = &mut self.tabs[self.active];
        a.draw(ctx, action);
        if std::mem::take(&mut a.close_tab) {
            close = Some(self.active)
        }
        let cycle = std::mem::take(&mut a.input.cycle);
        let created = a.created.take();
        #[cfg(target_os = "macos")]
        if a.dialog.is_none() {
            a.pending.extend(crate::mac::files())
        }
        let paths = std::mem::take(&mut a.pending);
        let prefs = a.prefs;
        for doc in &mut self.tabs {
            if doc.prefs.consensus != prefs.consensus {
                doc.sites = doc.a.sites_with(prefs.consensus)
            }
            doc.prefs = prefs;
        }
        if cycle != 0 {
            self.active = (self.active as isize + cycle as isize)
                .rem_euclid(self.tabs.len() as isize) as usize;
            ctx.request_repaint();
        }
        if let Some(i) = close {
            if self.tabs.len() == 1 {
                ctx.send_viewport_cmd(ViewportCommand::Close)
            } else if self.tabs[i].confirm() {
                if let Some((progress, _)) = &self.tabs[i].progress {
                    progress.store(usize::MAX, Ordering::Relaxed)
                }
                self.tabs.remove(i);
                if self.active > i || self.active == self.tabs.len() {
                    self.active -= 1
                }
            }
        }
        if let Some(data) = created {
            let mut doc = self.tabs[self.active].new_tab();
            doc.document(data, "Untitled".into());
            doc.dirty = true;
            self.active = self.tabs.len();
            self.tabs.push(doc);
        }
        for p in paths {
            self.open(p);
            ctx.request_repaint()
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_is_pinned_and_read_only() {
        let ctx = Context::default();
        let mut app = App::new(&ctx, None);
        app.act(&ctx, Action::Reference).unwrap();
        app.select(1, Modifiers::NONE);
        assert_eq!(app.reference, Some(0));
        for action in [
            Action::Gap,
            Action::Delete,
            Action::Duplicate,
            Action::AddConsensus,
            Action::Undo,
            Action::Rename,
        ] {
            assert!(app.act(&ctx, action).is_err());
        }
        assert!(!app.dirty);
        app.act(&ctx, Action::Reference).unwrap();
        assert_eq!(app.reference, None);
        app.act(&ctx, Action::Duplicate).unwrap();
        assert_eq!(app.a.rows[2].name, "D_AB019540.AIF-1");
        app.act(&ctx, Action::Undo).unwrap();
        app.act(&ctx, Action::SelectAll).unwrap();
        assert!(app.act(&ctx, Action::Reference).is_err());
        assert_eq!(app.selection.len(), 54);
    }

    #[test]
    fn consensus_uses_selected_rows_and_preserves_alignment_coordinates() {
        let ctx = Context::default();
        let mut app = App::new(&ctx, None);
        let data = formats::parse(">one\nATC\n>Consensus60\nGTC\n>three\nTAT")
            .unwrap()
            .0;
        app.document(data.clone(), "test".into());
        app.select(1, Modifiers::SHIFT);
        app.range = Some((1, 2));
        app.prefs.consensus.iupac = true;
        app.act(&ctx, Action::AddConsensus).unwrap();
        assert_eq!(app.a.rows[2].name, "Consensus60_2");
        assert_eq!(app.a.rows[2].text(), "RTC");
        assert_eq!(app.selection, vec![2]);
        app.act(&ctx, Action::Undo).unwrap();
        assert_eq!(app.a, data);
        assert!(!app.dirty);
    }

    #[test]
    fn motif_search_keeps_alignment_coordinates() {
        let seq = b"---aG-cTT---AGCTT";
        assert_eq!(find_motif(seq, 0, "AGC", true), Some(3));
        assert_eq!(find_motif(seq, 4, "AGC", true), Some(12));
        assert_eq!(find_motif(seq, 0, "AGC", false), Some(12));
        assert_eq!(find_motif(seq, 0, "G-C", true), Some(4));
    }

    #[test]
    fn undo_redo_reject_invalid_and_preserve_tree() {
        let ctx = Context::default();
        let mut app = App::new(&ctx, None);
        let original = app.a.clone();
        app.select(2, Modifiers::SHIFT);
        app.select(3, Modifiers::SHIFT);
        assert_eq!(app.selection, vec![0, 1, 2, 3]);
        app.act(&ctx, Action::Gap).unwrap();
        assert!(app.dirty);
        let after = app.a.clone();
        assert_ne!(after, original);
        app.act(&ctx, Action::Undo).unwrap();
        assert_eq!(app.a, original);
        assert!(!app.dirty);
        app.act(&ctx, Action::Redo).unwrap();
        assert_eq!(app.a, after);
        app.tree = Some(tree::parse("(A,B);").unwrap());
        app.col = 0;
        assert!(app.act(&ctx, Action::Back).is_err());
        assert!(app.tree.is_some());
        assert_eq!(app.a, after);
    }
    #[test]
    fn range_export_and_delete_are_undoable() {
        let ctx = Context::default();
        let mut app = App::new(&ctx, None);
        let a = formats::parse(">one\nACAAGTT\n>two\nACCCA").unwrap().0;
        app.document(a.clone(), "range".into());
        app.select(1, Modifiers::SHIFT);
        app.range = Some((3, 5));
        let subset = app.subset();
        assert_eq!(subset.rows[0].text(), "AGT");
        assert_eq!(subset.rows[1].text(), "CA-");
        app.act(&ctx, Action::DeleteRange).unwrap();
        assert_eq!(app.a.rows[0].text(), "ACAT");
        assert_eq!(app.a.rows[1].text(), "ACC");
        app.act(&ctx, Action::Undo).unwrap();
        assert_eq!(app.a, a);
        app.select(0, Modifiers::NONE);
        app.col = 6;
        app.act(&ctx, Action::Replace(b'T')).unwrap();
        assert_eq!(app.col, 6);
    }
    #[test]
    fn protein_preview_restores_source() {
        let ctx = Context::default();
        let mut app = App::new(&ctx, None);
        let original = app.a.clone();
        app.act(&ctx, Action::Protein(1)).unwrap();
        assert!(app.a.protein);
        assert!(app.act(&ctx, Action::Delete).is_err());
        app.act(&ctx, Action::Protein(0)).unwrap();
        assert_eq!(app.a, original);
        assert!(!app.dirty)
    }
    #[test]
    fn noncontiguous_edit_tracks_and_undo() {
        let ctx = Context::default();
        let mut app = App::new(&ctx, None);
        let mut a = formats::parse(">one\nAGCTGA\n>two\nACCCCG").unwrap().0;
        a.meta.tracks.insert("score".into(), "abcdef".into());
        a.meta.sites.insert("region".into(), vec![1, 2, 4]);
        app.document(a.clone(), "sample".into());
        app.mask = vec![0, 2, 5];
        assert_eq!(app.subset().rows[0].text(), "ACA");
        app.act(&ctx, Action::DeleteRange).unwrap();
        assert_eq!(app.a.rows[0].text(), "GTG");
        assert_eq!(app.a.meta.tracks["score"], "bde");
        assert_eq!(app.a.meta.sites["region"], [0, 2]);
        app.act(&ctx, Action::Undo).unwrap();
        assert_eq!(app.a, a);
        app.act(&ctx, Action::ReverseComplement).unwrap();
        assert_eq!(app.a.rows[0].text(), "TCAGCT");
        assert_eq!(app.a.rows[1], a.rows[1]);
    }
    #[test]
    fn tree_reorder_preserves_linked_selection_and_group() {
        let ctx = Context::default();
        let mut app = App::new(&ctx, None);
        let mut a = formats::parse(">first\nAGCTGA\n>second\nACCCCG\n>third\nTGTATA")
            .unwrap()
            .0;
        a.meta.groups.insert("pair".into(), vec![0, 1]);
        app.document(a.clone(), "sample".into());
        app.tree = Some(tree::parse("(third,first,second);").unwrap());
        app.tab = Tab::Tree;
        app.act(&ctx, Action::Reorder).unwrap();
        assert_eq!(app.selection, [1]);
        assert_eq!(app.a.meta.groups["pair"], [1, 2]);
        assert_eq!(app.a.rows[0].name, "third");
        assert!(app.tree.is_some());
        app.act(&ctx, Action::Undo).unwrap();
        assert_eq!(a, app.a);
    }
    #[test]
    fn independent_tabs_and_groups() {
        let ctx = Context::default();
        let mut ws = Workspace::new(&ctx, vec![]);
        let doc = &mut ws.tabs[0];
        doc.a.meta.groups.insert("group".into(), vec![1, 2]);
        doc.act(&ctx, Action::Duplicate).unwrap();
        assert_eq!(doc.a.meta.groups["group"], [2, 3]);
        ws.open("examples/example.nxs".into());
        assert_eq!(ws.tabs.len(), 2);
        assert!(!ws.tabs[1].dirty);
        assert!(ws.tabs[0].dirty);
        ws.tabs[0].act(&ctx, Action::Undo).unwrap();
        assert_eq!(ws.tabs[0].a.meta.groups["group"], [1, 2]);
    }
    #[test]
    fn reopening_saved_document_focuses_its_tab_and_source_opens_separately() {
        let ctx = Context::default();
        let dir = tempfile::tempdir().unwrap();
        for (suffix, data) in [("fa", ">one\nACT\n>two\nAGT"), ("nwk", "(one,two);")] {
            let source = dir.path().join(format!("source.{suffix}"));
            let saved = dir.path().join(format!("saved.{suffix}"));
            std::fs::write(&source, data).unwrap();
            let mut ws = Workspace::new(&ctx, vec![source.clone()]);
            let doc = &mut ws.tabs[0];
            if doc.standalone {
                doc.saved_tree = Some(saved.clone());
            } else {
                doc.saved = Some(saved.clone());
            }
            doc.save(false, false).unwrap();
            assert_eq!(doc.name, format!("saved.{suffix}"));
            ws.open(source);
            assert_eq!(ws.tabs.len(), 2);
            assert_eq!(ws.active, 1);
            ws.open(saved);
            assert_eq!(ws.active, 0);
            assert_eq!(ws.tabs.len(), 2);
        }
    }
    #[test]
    fn invalid_load_does_not_replace_document() {
        let ctx = Context::default();
        let mut app = App::new(&ctx, None);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("misleading.nwk");
        std::fs::write(&path, ">one\nACT\n>two\nAGT").unwrap();
        app.load(&path).unwrap();
        assert_eq!(app.a.rows.len(), 2);
        app.query = "#3".into();
        app.search();
        assert_eq!(app.col, 2);
        app.query = "two".into();
        app.search();
        assert_eq!(app.row, 1);
        std::fs::write(&path, "oops").unwrap();
        assert!(app.load(&path).is_err());
        assert_eq!(app.a.rows.len(), 2);
        assert_eq!(app.row, 1);
    }
}

#[cfg(test)]
#[path = "interaction_tests.rs"]
mod interaction_tests;
