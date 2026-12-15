//! AppKit menu actions enter the same dispatch path as the toolbar.
use crate::app::{Action, Tab};
use crate::settings::Section;
use eframe::egui::Context;
use muda::{
    Menu, MenuEvent, MenuItem, PredefinedMenuItem as Native, Submenu,
    accelerator::{Accelerator, Code, Modifiers},
};
use std::sync::mpsc::{self, Receiver};

pub struct MenuBar {
    _menu: Menu,
    rx: Receiver<String>,
}
impl MenuBar {
    pub fn new(ctx: &Context) -> Self {
        let menu = Menu::new();
        let item = |id: &str, label: &str, key: Option<Code>| {
            MenuItem::with_id(
                id,
                label,
                true,
                key.map(|k| Accelerator::new(Some(Modifiers::SUPER), k)),
            )
        };
        let app = Submenu::with_items(
            "SeaView",
            true,
            &[
                &Native::about(Some("About SeaView"), None),
                &item("settings", "Settings…", Some(Code::Comma)),
                &Native::separator(),
                &Native::hide(None),
                &Native::hide_others(None),
                &Native::show_all(None),
                &Native::separator(),
                &item("quit", "Quit SeaView", Some(Code::KeyQ)),
            ],
        )
        .unwrap();
        let file = Submenu::with_items(
            "File",
            true,
            &[
                &item("new", "New from Text…", Some(Code::KeyN)),
                &item("open", "Open…", Some(Code::KeyO)),
                &item("example", "Load Example", None),
                &Native::separator(),
                &item("save", "Save", Some(Code::KeyS)),
                &MenuItem::with_id(
                    "saveas",
                    "Save As…",
                    true,
                    Some(Accelerator::new(
                        Some(Modifiers::SUPER | Modifiers::SHIFT),
                        Code::KeyS,
                    )),
                ),
                &item("close", "Close Window", Some(Code::KeyW)),
            ],
        )
        .unwrap();
        let edit = Submenu::with_items(
            "Edit",
            true,
            &[
                &item("undo", "Undo", Some(Code::KeyZ)),
                &MenuItem::with_id(
                    "redo",
                    "Redo",
                    true,
                    Some(Accelerator::new(
                        Some(Modifiers::SUPER | Modifiers::SHIFT),
                        Code::KeyZ,
                    )),
                ),
                &Native::separator(),
                &Native::cut(None),
                &Native::copy(None),
                &Native::paste(None),
                &Native::select_all(None),
                &Native::separator(),
                &item("find", "Find…", Some(Code::KeyF)),
                &item("add", "Add Sequence…", None),
                &item("edit", "Edit Sequence…", None),
                &item("duplicate", "Duplicate Sequence", Some(Code::KeyD)),
                &item("consensus", "Add Consensus", None),
                &item("consensus_settings", "Consensus Options…", None),
            ],
        )
        .unwrap();
        let view = Submenu::with_items(
            "View",
            true,
            &[
                &item("alignment", "Alignment", Some(Code::Digit1)),
                &item("tree", "Tree", Some(Code::Digit2)),
                &item("dot", "Dot Plot", Some(Code::Digit3)),
                &item("reference", "Toggle Reference View", Some(Code::KeyR)),
                &Native::separator(),
                &Native::fullscreen(None),
            ],
        )
        .unwrap();
        let window = Submenu::with_items(
            "Window",
            true,
            &[&Native::minimize(None), &Native::maximize(None)],
        )
        .unwrap();
        let help =
            Submenu::with_items("Help", true, &[&item("help", "Quick Reference", None)]).unwrap();
        menu.append_items(&[&app, &file, &edit, &view, &window, &help])
            .unwrap();
        menu.init_for_nsapp();
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
            let _ = tx.send(e.id.0);
            ctx.request_repaint();
        }));
        Self { _menu: menu, rx }
    }
    pub fn action(&self) -> Option<Action> {
        use Action::*;
        Some(match self.rx.try_recv().ok()?.as_str() {
            "settings" => Settings(Section::Appearance),
            "consensus_settings" => Settings(Section::Consensus),
            "duplicate" => Duplicate,
            "reference" => Reference,
            "consensus" => AddConsensus,
            "new" => NewDocument,
            "open" => Open,
            "example" => Example,
            "save" => Save,
            "saveas" => SaveAs,
            "close" | "quit" => Quit,
            "undo" => Undo,
            "redo" => Redo,
            "find" => Find,
            "add" => Add,
            "edit" => Rename,
            "alignment" => View(Tab::Alignment),
            "tree" => View(Tab::Tree),
            "dot" => View(Tab::Dot),
            "help" => Help,
            _ => return None,
        })
    }
}
