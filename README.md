# SeaView in Rust

A desktop editor for multiple sequence alignments and Newick trees. This is an independent, partial port of [SeaView 5.1](https://doua.prabi.fr/software/seaview). The editor and analysis code are Rust. It uses egui for rendering, native file panels, and an AppKit menu bar on macOS.

![Alignment editor with the upstream example](docs/alignment.png)

[Dark appearance](docs/alignment-dark.png) · [Settings](docs/settings.png) · [Keyboard & mouse](docs/keyboard.png) · [Helper apps](docs/helper-apps.png) · [Residue palettes](docs/palettes.png) · [Reference view](docs/reference.png) · [Circular tree](docs/circular.png) · [Tree analysis](docs/inference.png) · Screenshots show the Linux build.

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

The Linux build needs a desktop session with OpenGL and a file portal. The CLI works without a display.

## Install helper apps

Choose **SeaView > Helper Apps** on macOS, **Align > Helper Apps**, or **Settings > Files & tools > Helper Apps**. Click **Install** beside a tool or **Install all missing**. You can continue editing during installation. Return to Helper Apps to check progress, retry a failed download or hover over an installed tool to see its path. Once the tool is ready, run the desired command. No restart is needed.

| Helper | Use |
| --- | --- |
| Clustal Omega | Alignment, including profile alignment |
| MUSCLE 5 | Multiple sequence alignment |
| MAFFT | Multiple sequence alignment |
| PhyML | Maximum likelihood trees |

SeaView checks your PATH before trying Homebrew and MacPorts locations. **Check again** rescans them. Installations are private to your account and take effect immediately, even if you cancel changes to Settings. A verified private copy takes precedence over system copies. A failed replacement leaves the active installation intact. SeaView never changes your login shell or replaces system tools.

Automatic installation supports Intel and Apple Silicon Macs and x86-64 Linux with curl in `/usr/bin` or on PATH. It uses HTTPS and pinned SHA-256 checksums for [micromamba](https://github.com/mamba-org/micromamba-releases/releases/tag/2.10.0-0) and the [conda-forge](https://conda-forge.org/) and [Bioconda](https://bioconda.github.io/) packages listed in [assets/helpers](assets/helpers). The installer checks the tool version before activating it. No sequence files or taxon names are sent to the download servers. Analysis runs locally.

The private copies live in `~/Library/Application Support/SeaView Rust/Helpers` on macOS or `$XDG_DATA_HOME/seaview-rs/helpers` on Linux (normally `~/.local/share/seaview-rs/helpers`). To remove all private helpers and the installer, quit SeaView and move that folder to the Trash.

## Open and edit

- **Open** shows all files immediately. Select several files, drop them into the window, or pass multiple paths on the command line. Each tab keeps its own edits, undo history and destinations. Command-W closes the current document. The Mac bundle registers alignment and tree extensions with Finder for Open With. Detection uses the actual contents, including gzip magic bytes. The suffix can be absent or misleading. The editor opens SeaView’s bundled example when launched without a path.
- **New from text** accepts pasted alignment text. Use Command-N or the three-dot menu. Use Control in place of Command on Linux.
- Click a cell to position the cursor. Click a row name to select it. Shift extends a range, and Command-click toggles rows. Double-click a name to edit it.
- Space or minus inserts a gap. Backspace removes a gap immediately to the left only when every selected row has one. Enable typing in **Edit** to replace residues. Press Escape to leave overwrite mode, then Escape again to clear the selection. Command-Z and Shift-Command-Z undo and redo in the active alignment, tree or text field.
- Drag across the ruler to mark columns, then copy or save the selected rows, or delete the marked columns across all rows. Drag either edge to resize a range, Command-drag to add another range, or Command-click to toggle one site. Click the ruler to clear the marks. Drag along the bottom overview to navigate.
- Command-F searches names or exact motifs, ignoring case. Enter repeats the search. Motif search skips gaps by default, but a query containing a dash matches gaps literally. Enter a one-based position such as `#151` to jump to a site. Switch the inferred sequence type using **Edit** if needed.
- **Save As** proposes a new file. An alignment's output format follows its extension. Command-S reuses the destination after a full save in the current session. Tree and alignment destinations are separate. Selections and protein previews require separate files. An export that omits notes or metadata leaves the document name, Save destination and unsaved changes intact. Choose NEXUS for a full save. Save the tree before changing its source alignment.
- **Data** manages site sets, species groups, annotation tracks and document notes. Positions count from 1. Enter ranges such as `1-6 12 20-25`, or use the variable-site and codon presets. Click **Select** next to a saved set or group to apply it. Click an annotation below the sequences to edit it.
- **Edit > Sequences** lets you add, edit, duplicate, delete or append rows. Paste and Append require matching sequence types. A pasted alignment with document metadata opens in its own tab to preserve those annotations. **Edit > Transform selected rows** can reverse, complement, exchange U and T, or remove gaps from selected sequences. **View as protein** previews frames 1–3 using the standard genetic code. Partial codons at the end are omitted. Ambiguous or partly gapped codons appear as X. Return to nucleotides to edit. Saving a preview exports a separate protein file.
- **Align** can operate on all rows, selected rows or marked intervals. For profile alignment select one profile and leave the other unselected. Clustal Omega aligns those two groups. SeaView sends all four tools short, unique ASCII identifiers such as `SV0000000A`. When results return, each identifier must match exactly one input row. This preserves full taxon names even if several share a long prefix or the tool changes row order. Alignments also retain notes and letter case. PhyML tree tips get their original labels before export. Missing, repeated or unrecognized identifiers cause the result to be rejected. Each marked interval is realigned separately. Site annotations stay at relative column offsets within that interval and are clipped if it shrinks.
- **Align > Concatenate by name** joins exact names, pads missing rows with question marks and adds a site set for the appended columns. Matching group names are combined. Save the result separately if either file has custom metadata.
- **Edit > Statistics** reports complete, variable and informative columns, missing data, gaps, GC percentage for nucleotides, and pairwise identity. Nucleotide comparisons count transitions and transversions. Pairs use comparable, unambiguous sites. Copy or export the table as TSV. Pairwise output is limited to 500 rows.
- **Dot plot** compares two ungapped rows at an adjustable exact-match length, up to 25 million site pairs. Click a match to select both rows and mark the corresponding sites in the gapped alignment.

## Keyboard and mouse

Press **F1** or choose **Shortcut reference** in the three-dot menu to search commands, key bindings and gestures. In **Settings > Keyboard & Mouse**, click a shortcut and press a new combination. Conflicts show the command that already uses it. Use **Reset** for one binding or **Reset shortcuts** for the keyboard and mouse defaults. **Save defaults** remembers changes across launches. Standard application commands such as Save, Undo and Copy are fixed.

| Action | Default Mac controls |
| --- | --- |
| Search | Command-F, then Enter or Shift-Enter. Command-G and Shift-Command-G repeat forward or backward. |
| Jump to a site | Command-L, type the one-based site number and press Enter. |
| Move or select | Arrows, Home, End and Page Up/Down. Hold Shift with arrows to extend a row or column range. |
| Scroll horizontally | `[` and `]` move five sites. `<` and `>` move 50. |
| Move rows | Option-Up or Option-Down. Drag selected names to move them as a block. Drag unselected names to select a range. |
| Edit gaps | `-` or Space inserts a gap in selected rows. Delete removes a gap on the left. `+` and `_` do the same in unselected rows. |
| Repeat | Type digits before a move or edit. For example, `45-` inserts 45 gaps in one undo step. Escape cancels a pending count. |
| Edit residues | F2 opens the current sequence. F4 toggles overwrite mode. |
| Copy and paste | Command-C copies the selection as FASTA. Command-V in the grid appends alignment rows in one undo step. Pasted alignments with document metadata open in a new tab. |
| Zoom | Command-plus, Command-minus and Command-0 zoom in, zoom out and reset. Pinch to zoom around the pointer. |
| Change views | Command-1, Command-2 and Command-3 select the alignment, tree and dot plot. |
| Switch documents | Shift-Command-`[` and Shift-Command-`]`. Middle-click a document tab to close it. |

On Linux, use Control for Command and Alt for Option. Right-click a row, cell, ruler, annotation, tree node, dot plot or document tab for related actions. Drag near the edge of the alignment to scroll.

**Classic SeaView** changes name clicks to toggle rows. Command-click extends a range and Shift-click selects a single row. A ruler click toggles one site. **DNA keys** optionally maps H, J, K and L to GATC, TCGA or ACGT. With a mapping enabled, Space enters N in nucleotide overwrite mode. Use `-` to insert gaps.

## Trees

**Tree** opens an associated tree when available. Otherwise it builds a neighbor-joining tree using observed differences. **Edit > Associated trees** links a Newick file or switches between embedded trees. The tree toolbar switches between rectangular and circular layouts. Toggle **Lengths** to display topology alone. Negative lengths are drawn as zero and retained in Newick.

Choose a tool, then click a node to rotate, reroot at the midpoint of a branch, select the corresponding alignment rows or focus on a subtree. Command-click a node to add or remove its linked rows. Click **Full tree** to leave subtree view. Selected rows highlight matching tips. In the **Tree** menu, reorder the alignment by tip order, store a tree in the alignment, undo a tree edit or export the displayed subtree as PDF or SVG. Save As in tree view writes the whole Newick tree.

**Build** in tree view or **Edit > Build tree** opens analysis settings. Use all rows or the current selection, optionally restricted to marked sites. The complete-data option discards any column with a missing, ambiguous or gapped entry.

| Method | Options and limits |
| --- | --- |
| Neighbor joining and BioNJ | Observed distance for either sequence type. JC69, K2P, HKY and LogDet for nucleotides. Poisson and Kimura for proteins. Undefined distances stop the analysis. |
| Parsimony | Stepwise addition with unordered Fitch scoring. Ties follow input order. A heuristic search with at most 100 rows. |
| PhyML | Available from Helper Apps. Requires at least four rows. Select a DNA or protein model and optionally SH-like support when bootstrap is off. |

Tree inference accepts 2–500 uniquely named rows. Standard bootstrap and transfer bootstrap expectation (TBE) resample columns with a seed. They require four or more rows and report percentages on internal splits. The editor checks cancellation between replicates. PhyML starts a separate process per replicate. Save or embed a tree before changing the alignment.

## Settings and comparison

Open **SeaView > Settings** with Command-comma or choose **Settings** in the three-dot menu. **Apply once** changes the current session. **Save defaults** also remembers the choices after restarting. **Reset all** resets the panel, and **Cancel** discards pending changes.

- **Appearance** controls the theme, zoom, name column width, original letter case, background colors, nucleotide palette, inspector and overview. The toolbar color menu also offers codons by translated amino acid and protein hydropathy. The display choices leave sequence data unchanged.
- **Consensus** previews up to 30 sites from the selected rows. The grid header uses all rows. Choose **Edit > Consensus > Add consensus** to insert a full-width consensus of the selected rows below the last selected row. The insertion ignores marked columns to keep sites aligned. Command-Z undoes it.
- **Files & tools** controls full FASTA headers, searching across gaps, the default format for full alignment exports, which external aligner appears first, tree scaling and dot plot match length. Open always detects the file format from its contents.
- **Reference view** uses the selected sequence as a fixed reference. Select one row and press Command-R, or choose **Use selected row as reference** in the color menu. Matching residues in other rows appear as dots. You can search, select and export original data. Exit with Escape or Command-R to edit again.
- **Edit** also lets you select all rows or duplicate the current row. Duplicate names use a `D_` prefix and a numeric suffix when needed.

### Residue palettes

Use the toolbar color menu to switch immediately, or **Settings > Appearance > Palette** to preview and save a default. Hover over a nucleotide in the preview to see which bases it represents. Palettes work independently of the IUPAC consensus option.

| Palette | Colors |
| --- | --- |
| Modern | The default palette with customizable A, C, G and T/U colors. |
| SeaView 5.1 | Red A, green C, yellow G, blue T/U and neutral ambiguities. Includes the original eight protein color groups. |
| IUPAC Spectrum | A distinct hue for every nucleotide ambiguity code. |
| IUPAC Blends | Averages the classic SeaView colors of the possible bases for each ambiguity code. |
| IUPAC Contrast | Blue, orange, green and pink for the four bases with distinct ambiguity colors. |

T and U share a color. Turn off **Colored backgrounds** for colored text adjusted to the light or dark appearance. For files without a declared type, SeaView recognizes ambiguity-rich IUPAC nucleotide sequences when all four bases occur and all letters are nucleotide codes. You can override the inferred type in **Edit**.

Consensus requires 60% agreement by default. Gaps are ignored unless enabled. A tie between a counted gap and a leading residue gives N or X. Absent sequence tails never count as votes. Without IUPAC, nucleotide N is excluded from the denominator. Unresolved sites use N for nucleotides or X for proteins. With IUPAC on, nucleotide symbols are combined by decreasing frequency, pooling ties until the threshold is reached. The conservation bars show the frequency of the most common non-gap symbol over all rows.

Preferences live in `~/Library/Application Support/SeaView Rust/settings.json` on macOS and `$XDG_CONFIG_HOME/seaview-rs/settings.json` (normally `~/.config/seaview-rs/settings.json`) on Linux. The CLI keeps its own defaults.

## File support and limits

| Format | Output extension | Handling |
| --- | --- | --- |
| FASTA | .fasta, .fa, .fna, .faa | By default the first word is the name and the remainder is a note. Full header mode treats the entire header as the name. |
| NEXUS | .nxs, .nex | One DNA, RNA or protein matrix, quoted labels, taxon notes, sets, SeaView headers, footers, and associated trees. |
| CLUSTAL | .aln | Blocked alignment, no notes. |
| PHYLIP | .phy | Reads sequential and interleaved matrices. Writes relaxed names. |
| MASE | .mase | Per-sequence comments, global header, segments, groups, annotation lines and trees. |
| MSF | .msf | Alignment with per-row checksums, no notes. |
| Newick | .nwk, .tre | One tree with labels and optional lengths. |

Keep original files. Unchanged NEXUS and MASE saves reuse the input text after decoding and newline normalization. Structural edits rebuild the supported metadata. Opaque NEXUS commands are carried through where possible, but their internal row and site references cannot be updated automatically. Other formats can omit metadata. Standalone Newick export omits comments. Export is uncompressed.

NEXUS, CLUSTAL, PHYLIP and MSF pad shorter rows with gaps. Names containing spaces require NEXUS, MASE or full FASTA headers. FASTA cannot distinguish a multiword name from a separate note in full header mode.

Database retrieval, alternate genetic codes, reconciliation, alignment printing and full upstream CLI compatibility remain outside this version.

## Command line

```sh
target/release/seaview convert examples/example.nxs example.fasta
target/release/seaview tree examples/example.nxs example.nwk
target/release/seaview translate examples/example.nxs protein.nxs
target/release/seaview stats examples/example.nxs summary.tsv
target/release/seaview bionj examples/example.nxs bionj.nwk
target/release/seaview draw bionj.nwk tree.svg
target/release/seaview circular bionj.nwk tree.pdf
```

The commands `parsimony`, `phyml`, `clustalo`, `muscle` and `mafft` take the same input and output path arguments. CLI writes replace the specified output path.

## Verification and provenance

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked -- --include-ignored
```

The last command requires all three external aligners and PhyML. The reference archive is separate from the build. Run `./upstream/fetch.sh` to download, verify and unpack the pinned SeaView 5.1 archive in `upstream/seaview/`. Its manual is `upstream/seaview/seaview.html`. Reference files include `use_mase_files.cxx` and `nexus.cxx` for formats, `seaview.cxx` for editing, `align.cxx` for external tools, and `treedraw.cxx` for tree display. No upstream object files are linked.

See [NOTICE](NOTICE) for attribution and [LICENSE](LICENSE) for the GNU GPL.
