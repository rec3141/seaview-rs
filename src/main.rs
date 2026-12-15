mod app;
mod build_tree;
mod chrome;
mod grid;
mod helper_apps;
#[cfg(target_os = "macos")]
mod mac;
mod organize;
mod plots;
mod residues;
mod settings;
mod shortcuts;

use eframe::egui;
use seaview::{Result, align, formats, tree, write_file};
use std::path::PathBuf;

fn main() {
    if let Err(e) = run() {
        eprintln!("SeaView — {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let subcommand = matches!(
        args.first().and_then(|arg| arg.to_str()),
        Some(
            "draw"
                | "circular"
                | "convert"
                | "tree"
                | "bionj"
                | "parsimony"
                | "phyml"
                | "stats"
                | "translate"
                | "clustalo"
                | "muscle"
                | "mafft"
        )
    );
    if (subcommand && (args.len() > 1 || !args[0].is_file()))
        || args
            .first()
            .is_some_and(|s| s.to_string_lossy().starts_with('-'))
    {
        const HELP: &str = "seaview [FILE ...]\nseaview draw|circular TREE OUTPUT.svg|OUTPUT.pdf\nseaview convert|tree|bionj|parsimony|phyml|stats|translate|clustalo|muscle|mafft INPUT OUTPUT\nOutput alignment format follows the filename extension. Tree output is Newick.";
        if args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help")) {
            println!("{HELP}");
            return Ok(());
        }
        if args.len() != 3 {
            return Err(HELP.into());
        }
        if matches!(args[0].to_str(), Some("draw" | "circular")) {
            let formats::Document::Tree(t) = formats::open(&args[1])? else {
                return Err("Expected Newick input".into());
            };
            let svg = plots::render(&t, args[0].to_str() == Some("circular"));
            let ext = args[2]
                .extension()
                .and_then(|s| s.to_str())
                .map(str::to_ascii_lowercase);
            return match ext.as_deref() {
                Some("pdf") => seaview::write_bytes(&args[2], &plots::pdf(&svg)?),
                Some("svg") => write_file(&args[2], &svg),
                _ => Err("Use .svg or .pdf".into()),
            };
        }
        let formats::Document::Alignment(a, _) = formats::open(&args[1])? else {
            return Err("Expected an alignment".into());
        };
        let output = &args[2];
        let a = match args[0].to_str() {
            Some("stats") => return write_file(output, &a.report()),
            Some(name @ ("bionj" | "parsimony" | "phyml")) => {
                use seaview::inference::{Config, Method, infer};
                let method = match name {
                    "bionj" => Method::BioNJ,
                    "phyml" => Method::PhyML,
                    _ => Method::Parsimony,
                };
                return write_file(
                    output,
                    &infer(
                        &a,
                        Config {
                            method,
                            ..Default::default()
                        },
                    )?
                    .newick(),
                );
            }
            Some("tree") => return write_file(output, &tree::join(&a)?.newick()),
            Some("convert") => a,
            Some("translate") => a.translated(0)?,
            Some("clustalo") => align::run(a, align::Tool::Clustal)?,
            Some("muscle") => align::run(a, align::Tool::Muscle)?,
            Some("mafft") => align::run(a, align::Tool::Mafft)?,
            _ => return Err(HELP.into()),
        };
        let f = formats::Format::by_ext(output.extension().and_then(|v| v.to_str()).unwrap_or(""))?;
        return write_file(output, &formats::encode(&a, f)?);
    }
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/SeaView.png"))
        .map_err(|e| e.to_string())?;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1250., 790.])
            .with_min_inner_size([880., 560.])
            .with_icon(icon),
        ..Default::default()
    };
    #[cfg(target_os = "macos")]
    let _finder = mac::register();
    eframe::run_native(
        "SeaView",
        options,
        Box::new(move |cc| Ok(Box::new(app::Workspace::new(&cc.egui_ctx, args)))),
    )
    .map_err(|e| e.to_string())
}
