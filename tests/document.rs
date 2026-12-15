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
