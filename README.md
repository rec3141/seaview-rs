# SeaView in Rust

A desktop editor for multiple sequence alignments and Newick trees. This is an independent, partial port of [SeaView 5.1](https://doua.prabi.fr/software/seaview). The editor and analysis code are Rust. It uses egui for rendering, native file panels, and an AppKit menu bar on macOS.

![Alignment editor with the upstream example](docs/alignment.png)

[Dark appearance](docs/alignment-dark.png) · Both screenshots show the Linux release build.

## Run

With stable Rust and Cargo installed, run these commands in the project directory.

```sh
cargo run --release --locked
cargo run --release --locked -- path/to/alignment
```

On macOS, install Xcode Command Line Tools and Rust via rustup. Build a local app with the first command or a universal Intel and Apple Silicon app with the second.

```sh
./scripts/macos.sh
./scripts/macos.sh --universal
```

The script targets macOS 12 or newer, creates `dist/SeaView.app`, verifies the ad hoc signature, runs conversion and tree smoke tests, and writes `dist/SeaView-macOS.zip`. Public distribution would need Developer ID signing and notarization. The GitHub Actions workflow runs the universal build on macOS. No hosted run is required for a local build.

The Linux build needs a desktop session with OpenGL and a file portal. The CLI works without a display. Optional external tools are Clustal Omega (`clustalo`), MUSCLE 5 (`muscle`), and MAFFT (`mafft`). The editor checks Homebrew and MacPorts binary directories and PATH. These programs are installed separately.

## Open and edit

- **Open** shows all files immediately. Drag one file into the window, use Command-O, or pass a path on the command line. Detection uses the actual contents, including gzip magic bytes. The suffix can be absent or misleading. The editor opens SeaView’s bundled example when launched without a path.
- **New from text** accepts pasted alignment text. Use Command-N or the three-dot menu. Use Control in place of Command on Linux.
- Click a cell to position the cursor. Click a row name to select it. Shift extends a range, and Command-click toggles rows. Double-click a name to edit it.
- Space or minus inserts a gap. Backspace removes a gap immediately to the left only when every selected row has one. Enable typing in **Edit** to replace residues. Escape turns typing off and clears selections. Command-Z undoes alignment changes and Shift-Command-Z redoes them.
- Drag across the ruler to mark columns, then copy or save the selected rows, or delete the marked columns across all rows. Click the ruler to clear the mark. Drag along the bottom overview to navigate.
- Command-F searches names or exact motifs, ignoring case. Enter repeats the search. Enter a one-based position such as `#151` to jump to a site. Switch the inferred sequence type using **Edit** if needed.
- **Save As** proposes a new file. An alignment's output format follows its extension. Command-S reuses the destination after a full save in the current session. Tree and alignment destinations are separate. Save the tree before changing its source alignment.
- **Align** works on all rows. Each run uses a private temporary directory and temporary identifiers. The editor restores row order, name, note, and letter case and checks that ungapped residues match before accepting results.
- **Tree** builds a neighbor-joining tree from 2–500 rows using uncorrected p-distances over pairwise comparable sites. Click internal nodes to reverse child order. Negative branch lengths are drawn as zero and retained in Newick. **Dot plot** compares two ungapped rows at an adjustable exact-match length, up to 25 million site pairs.

## File support and limits

| Format | Output extension | Handling |
| --- | --- | --- |
| FASTA | .fasta, .fa, .fna, .faa | First header word is the name, remainder is the note. |
| NEXUS | .nxs, .nex | One DNA, RNA or protein matrix plus simple TAXON text notes. Quoted labels supported. |
| CLUSTAL | .aln | Blocked alignment, no notes. |
| PHYLIP | .phy | Reads sequential and interleaved matrices. Writes relaxed names. |
| MASE | .mase | Per-sequence comments, no global headers. |
| MSF | .msf | Alignment with per-row checksums, no notes. |
| Newick | .nwk, .tre | One tree with labels and optional lengths. |

Keep original files. Re-exporting writes supported sequence data and notes only. It omits embedded trees, sets, rich metadata, and Newick comments. Export is uncompressed. NEXUS, CLUSTAL, PHYLIP, and MSF pad shorter rows with gaps. For names containing spaces, save as NEXUS or MASE. Translation uses the standard genetic code in frame 1, drops incomplete terminal codons, and treats ambiguous or partly gapped codons as X. It replaces the alignment and can be undone.

The viewer shows one document at a time. Database retrieval, profile and subsequence alignment, named species/site sets, alternate genetic codes, advanced tree inference and support methods, rerooting, reconciliation, print/PDF output, and full upstream CLI compatibility remain outside this version. This build has no Finder file association. Use Open or drop a file into the window.

## Command line

```sh
target/release/seaview convert examples/example.nxs example.fasta
target/release/seaview tree examples/example.nxs example.nwk
target/release/seaview translate examples/example.nxs protein.nxs
```

The commands `clustalo`, `muscle`, and `mafft` take the same input and output path arguments. CLI writes replace the specified output path.

## Verification and provenance

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked -- --include-ignored
```

The last command requires all three external aligners. The reference archive is separate from the build. Run `./upstream/fetch.sh` to download, verify and unpack the pinned SeaView 5.1 archive in `upstream/seaview/`. Its manual is `upstream/seaview/seaview.html`. Reference files include `use_mase_files.cxx` and `nexus.cxx` for formats, `seaview.cxx` for editing, `align.cxx` for external tools, and `treedraw.cxx` for tree display. No upstream object files are linked.

See [NOTICE](NOTICE) for attribution and [LICENSE](LICENSE) for the GNU GPL.
