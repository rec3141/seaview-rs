use seaview::formats::{Format, encode, parse};
const DOC: &str = "#NEXUS
BEGIN DATA; DIMENSIONS NTAX=3 NCHAR=6; FORMAT DATATYPE=DNA; MATRIX
'a one' A--TCG
b A--GTT
c G--TCA
; END;
BEGIN SETS; CHARSET 'Odd sites'=1-6\\2; TAXSET 'pair'='a one' c; END;
BEGIN SEAVIEW; TEXT HEADER TEXT='notes'; TEXT FOOTER='score' TEXT='12 456'; END;
BEGIN TREES; TRANSLATE 1 'a one',2 b,3 c; TREE 'first'=(1,(2,3)); END;
BEGIN CUSTOM; key='a;b'; END;";
#[test]
fn document_roundtrip() {
    let (mut a, f) = parse(DOC).unwrap();
    assert_eq!(encode(&a, f).unwrap(), DOC);
    assert_eq!(a.meta.sites["Odd sites"], [0, 2, 4]);
    assert_eq!(a.meta.groups["pair"], [0, 2]);
    assert_eq!(a.meta.trees[0].1, "('a one',(b,c));");
    a.strip_empty().unwrap();
    assert_eq!(a.meta.tracks["score"], "1456");
    assert_eq!(a.meta.sites["Odd sites"], [0, 2]);
    let raw = encode(&a, f).unwrap();
    assert!(raw.contains("key='a;b';"));
    assert_eq!(parse(&raw).unwrap().0, a);
    a.meta.extra.clear();
    let raw = encode(&a, Format::Mase).unwrap();
    assert!(raw.contains(";;# of segments=2 Odd sites"));
    assert_eq!(parse(&raw).unwrap().0, a);
    let subset = a.select_data(&[1, 2], &[0, 2]);
    assert_eq!(subset.meta.groups["pair"], [1]);
    assert_eq!(subset.meta.tracks["score"], "15");
}
#[test]
fn concatenation_and_stats() {
    let mut a = parse(">a\nAC\n>b\nAT\n>c\nAT\n>d\nAC").unwrap().0;
    assert!(a.report().contains("Parsimony informative\t1"));
    assert!(a.report().contains("a\tb\t2\t50.00\t1\t0"));
    let mut b = parse(">b\nATG\n>e\nATT").unwrap().0;
    b.meta.groups.insert("extra".into(), vec![0, 1]);
    a.concatenate(b, "second").unwrap();
    assert_eq!(a.rows[0].text(), "AC???");
    assert_eq!(a.rows[1].text(), "ATATG");
    assert_eq!(a.rows[4].text(), "??ATT");
    assert_eq!(a.meta.groups["extra"], [1, 4]);
    assert_eq!(a.meta.sites["second"], [2, 3, 4]);
}
#[test]
#[ignore = "requires Clustal Omega"]
fn align_regions_and_profiles() {
    use seaview::align::{Tool, region};
    let mut a = parse(">a\nTAC-GTTT\n>b\nTACCGAAT\n>c\nTGCGGTTA\n>d\nTGCG-TTA")
        .unwrap()
        .0;
    for (i, r) in a.rows.iter_mut().enumerate() {
        r.name = format!("{} β {i}", "isolate".repeat(100));
        r.note = format!("row {i}");
    }
    let aligned = region(a.clone(), Tool::Clustal, &[1, 0], &[1, 2, 3, 4, 5], false).unwrap();
    assert_eq!(aligned.rows[2], a.rows[2]);
    assert_eq!(aligned.rows[0].name, a.rows[0].name);
    assert!(aligned.rows[0].text().ends_with("TT"));
    let result = region(a.clone(), Tool::Clustal, &[0, 2], &[], true).unwrap();
    for (x, y) in result.rows.iter().zip(a.rows) {
        assert_eq!(x.name, y.name);
        assert_eq!(x.note, y.note);
        assert_eq!(x.text().replace('-', ""), y.text().replace('-', ""))
    }
}
#[test]
fn reroot_and_order() {
    use seaview::tree;
    let mut t = tree::parse("((a:1,b:2):3,(c:4,d:5):6);").unwrap();
    t.reroot(&[0, 1]).unwrap();
    assert_eq!(t.newick().trim(), "(b:1,(a:1,(c:4,d:5):9):1);");
    let a = parse(">a\nAA\n>c\nAG\n>b\nAC\n>d\nAT").unwrap().0;
    assert_eq!(a.tree_order(&t).unwrap(), vec![2, 0, 1, 3]);
    assert!(t.reroot(&[4]).is_err());
}
#[test]
fn vector_outputs() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("tree");
    std::fs::write(&input, "((a:1,'B & C':1)98:1,d:2);").unwrap();
    for (cmd, ext, key) in [("draw", "svg", "B &amp; C"), ("circular", "pdf", "%PDF-")] {
        let path = dir.path().join(format!("tree.{ext}"));
        assert!(
            std::process::Command::new(env!("CARGO_BIN_EXE_seaview"))
                .arg(cmd)
                .arg(&input)
                .arg(&path)
                .status()
                .unwrap()
                .success()
        );
        assert!(String::from_utf8_lossy(&std::fs::read(path).unwrap()).contains(key));
    }
}

#[test]
fn residue_edits_keep_vendor_and_translation_blocks() {
    let raw = DOC
        .replace("TREE 'first'", "TREE 'a=b'")
        .replace("key='a;b';", "FORMAT DATATYPE=STANDARD; key='a;b';");
    let (mut a, f) = parse(&raw).unwrap();
    a.rows[0].seq[0] = b'T';
    let out = encode(&a, f).unwrap();
    assert!(out.contains("TRANSLATE 1 'a one',2 b,3 c; TREE 'a=b'=(1,(2,3));"));
    assert!(out.contains("BEGIN CUSTOM; FORMAT DATATYPE=STANDARD; key='a;b'; END;"));
    assert_eq!(parse(&out).unwrap().0, a);
    assert_eq!(a.meta.trees[0], ("a=b".into(), "('a one',(b,c));".into()));
}

#[test]
fn nexus_positions_are_distinct_from_quoted_numeric_taxa() {
    let mut a = parse(">2\nACGT\n>1\nAGGT\n>1-2\nAAGT").unwrap().0;
    a.meta.groups.insert("first".into(), vec![0]);
    a.meta.groups.insert("two".into(), vec![0, 1]);
    a.rows[1].note = "second row".into();
    let text = encode(&a, Format::Nexus).unwrap();
    assert_eq!(parse(&text).unwrap().0, a);
    let named = text
        .replace("'first' = 1;", "'first' = '2';")
        .replace("'two' = 1-2;", "'two' = '2' '1';")
        .replace("TEXT TAXON=2 ", "TEXT TAXON='1' ");
    assert_eq!(parse(&named).unwrap().0, a);
}

#[test]
fn nexus_residue_edits_use_declared_gap_character() {
    for gap in ['.', '~'] {
        let input = format!(
            "#NEXUS\nBEGIN DATA; DIMENSIONS NTAX=2 NCHAR=3; FORMAT DATATYPE=DNA GAP={gap}; MATRIX\na A{gap}G\nb TTT\n; END;"
        );
        let (mut doc, fmt) = parse(&input).unwrap();
        doc.rows[1].seq[2] = b'-';
        let saved = encode(&doc, fmt).unwrap();
        assert!(saved.contains(&format!("GAP={gap}")));
        assert!(saved.contains(&format!("'a' A{gap}G")), "{saved}");
        assert!(saved.contains(&format!("'b' TT{gap}")));
        assert_eq!(parse(&saved).unwrap().0, doc);
    }
}

#[test]
fn concatenation_keeps_distinct_tree_names_and_notes() {
    let mut a = parse(">a note\nAC\n>b\nAT").unwrap().0;
    a.meta.add_tree("Tree 1".into(), "(a,b);".into());
    let mut b = a.clone();
    b.meta.trees[0].1 = "(b,a);".into();
    a.concatenate(b, "part").unwrap();
    assert_eq!(a.rows[0].note, "note\nnote");
    assert_eq!(a.meta.trees.len(), 2);
    assert_ne!(a.meta.trees[0].0, a.meta.trees[1].0);
    assert_eq!(parse(&encode(&a, Format::Nexus).unwrap()).unwrap().0, a);
}

#[test]
fn ragged_gap_counts_include_implicit_tails() {
    let a = parse(">short\nA-CG\n>long\nACGTACGT").unwrap().0;
    assert_eq!(a.rows[0].gaps(a.width()), 5);
    assert!(a.report().contains("short\t3\t5\t0"));
}

#[test]
fn nexus_taxa_rebuild_after_edits_and_reordered_interleaving() {
    let text = "#NEXUS
BEGIN TAXA; DIMENSIONS NTAX=3; TAXLABELS [source note] 'a one' beta gamma; END;
BEGIN CHARACTERS; DIMENSIONS NCHAR=4; FORMAT DATATYPE=DNA INTERLEAVE; MATRIX
'a one' AA
beta CC
gamma GG

gamma TT
'a one' AC
beta GT
; END;";
    let (mut a, fmt) = parse(text).unwrap();
    assert_eq!(
        a.rows.iter().map(|r| r.text()).collect::<Vec<_>>(),
        ["AAAC", "CCGT", "GGTT"]
    );
    assert_eq!(encode(&a, fmt).unwrap(), text);
    a.rows.remove(1);
    a.rows[0].name = "renamed".into();
    let output = encode(&a, fmt).unwrap();
    assert!(output.contains("NTAX=2"));
    assert!(output.contains("[source note]"));
    assert!(!output.contains("TAXLABELS") && !output.contains("beta"));
    assert_eq!(parse(&output).unwrap().0, a);
    assert!(parse(&text.replace("beta GT", "gamma GT")).is_err());
    assert!(seaview::metadata::positions(".", 0).is_err());
}

#[test]
fn cli_subcommands_take_priority_over_names_in_current_directory() {
    let dir = tempfile::tempdir().unwrap();
    let run = |cmd: &str, input: &str, out: &str| {
        std::fs::write(dir.path().join(cmd), "unrelated").unwrap();
        let result = std::process::Command::new(env!("CARGO_BIN_EXE_seaview"))
            .current_dir(dir.path())
            .args([cmd, input, out])
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        std::fs::read_to_string(dir.path().join(out)).unwrap()
    };
    std::fs::write(dir.path().join("input"), ">a\nACGT\n>b\nACCT\n>c\nACTT").unwrap();
    assert!(run("stats", "input", "out.tsv").contains("a\tb"));
    assert!(run("tree", "input", "out.nwk").trim_end().ends_with(';'));
    assert!(run("draw", "out.nwk", "out.SVG").contains("<svg"));
}
