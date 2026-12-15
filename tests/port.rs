use seaview::{
    align::{self, Tool},
    formats::{Format, encode, parse},
    tree,
};
const EXAMPLE: &str = include_str!("../examples/example.nxs");
const SMALL: &str = ">alpha\nATG---TAA\n>beta\nATGCCCTGA\n>gamma\nATGAAATAA";
#[test]
fn upstream_example() {
    let (a, f) = parse(EXAMPLE).unwrap();
    assert_eq!(f, Format::Nexus);
    assert_eq!((a.rows.len(), a.width(), a.protein), (54, 456, false));
    assert_eq!(a.rows[1].name, "AB019540.AIF-1");
    assert!(a.rows[0].note.contains("CDS"));
    assert_eq!(parse(&encode(&a, f).unwrap()).unwrap().0, a);
    assert_eq!(tree::join(&a).unwrap().leaves(), 54);
}
#[test]
fn round_trips() {
    let a = parse(SMALL).unwrap().0;
    for f in Format::ALL {
        assert_eq!(parse(&encode(&a, f).unwrap()).unwrap(), (a.clone(), f));
    }
}
#[test]
fn malformed() {
    for s in [
        "",
        "garbage",
        ">",
        "1 8\nA ACGT",
        "; incomplete",
        ">a\nAC!A",
        "#NEXUS\nBEGIN DATA;MATRIX a AA;END;",
    ] {
        assert!(parse(s).is_err(), "{s}");
    }
    for s in ["(x,y", "(,);", "(x:NaN,y);", "(a,b);(c,d);"] {
        assert!(tree::parse(s).is_err());
    }
}
#[test]
fn interleaved_and_strict() {
    let s = "#NEXUS\nbegin data; dimensions ntax=2 nchar=6; format datatype=DNA interleave; matrix\n'O''Brien' ACG\nb AAA\n\n'O''Brien' ATG\nb TGT\n;end;";
    let a = parse(s).unwrap().0;
    assert_eq!(a.rows[0].name, "O'Brien");
    assert_eq!(a.rows[0].text(), "ACGATG");
    for ph in [
        "2 6\na ACG\nb AAA\n\nATG\nTGT",
        "2 6\n0123456789ACGATG\nabcdefghijAAATGT",
    ] {
        let b = parse(ph).unwrap().0;
        assert_eq!(b.rows[1].text(), "AAATGT");
    }
}
#[test]
fn edit_and_translate() {
    let mut a = parse(SMALL).unwrap().0;
    let before = a.clone();
    a.insert_gap(&[0, 2], 2);
    assert!(a.backspace(&[0, 1], 3).is_err());
    a.backspace(&[0, 2], 3).unwrap();
    assert_eq!(a, before);
    a.insert_gap(&[0, 1, 2], 3);
    a.strip_empty().unwrap();
    assert_eq!(a, before);
    let t = a.translated(0).unwrap();
    assert_eq!(t.rows[0].text(), "M-*");
    assert_eq!(t.rows[1].text(), "MP*");
    assert_eq!(a.sites()[3].gaps, 1);
    assert!(a.sites()[3].variable);
}
#[test]
fn newick_and_distances() {
    let n = tree::parse("[tree] ('a,b':0.4,(z:1e-2,'c''d':0.2)98:0.5);").unwrap();
    assert_eq!(tree::parse(&n.newick()).unwrap(), n);
    let pair = parse(">a\nACT-\n>b\nAGTA").unwrap().0;
    let t = tree::join(&pair).unwrap();
    assert!((t.children[0].length.unwrap() - 1. / 6.).abs() < 1e-9);
    assert!(tree::join(&parse(">a\nA--\n>b\n--T").unwrap().0).is_err());
}
#[test]
#[ignore = "requires clustalo, mafft and muscle 5"]
fn installed_aligners() {
    let mut a = parse(
        ">alpha note\nATGCTGAACCAAATTTGCT\n>beta\nATGCCAAATTTGCT\n>gamma\nATGCTGAACCAAAtttGCT",
    )
    .unwrap()
    .0;
    for (i, r) in a.rows.iter_mut().enumerate() {
        r.name = format!("{} strain 'β' (isolate), {i}", "same-prefix-".repeat(120));
    }
    for tool in [Tool::Clustal, Tool::Mafft, Tool::Muscle] {
        let b = align::run(a.clone(), tool).unwrap();
        for (x, y) in a.rows.iter().zip(&b.rows) {
            assert_eq!(x.name, y.name);
            assert_eq!(x.note, y.note);
            assert_eq!(x.text(), y.text().replace('-', ""));
        }
    }
}

#[test]
fn detect_contents_without_suffix_or_filter() {
    use seaview::formats::{Document, open};
    use std::io::Write;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tree.fasta");
    std::fs::write(&path, "[&R] ('north shore',bay);").unwrap();
    assert!(matches!(open(&path).unwrap(),Document::Tree(t) if t.leaves()==2));
    let path = dir.path().join("alignment.nwk");
    std::fs::write(&path, "\u{feff}>a\rATAC\r>b\rATGC\r").unwrap();
    assert!(matches!(open(&path).unwrap(),Document::Alignment(a,Format::Fasta) if a.rows.len()==2));
    for f in Format::ALL {
        let a = parse(SMALL).unwrap().0;
        let path = dir.path().join("no suffix");
        let text = encode(&a, f).unwrap();
        std::fs::write(&path, &text).unwrap();
        assert!(matches!(open(&path).unwrap(),Document::Alignment(b,fmt) if b==a && fmt==f));
        let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gzip.write_all(text.as_bytes()).unwrap();
        std::fs::write(&path, gzip.finish().unwrap()).unwrap();
        assert!(matches!(open(&path).unwrap(),Document::Alignment(b,fmt) if b==a && fmt==f));
    }
}

#[test]
fn numeric_names_in_blocks() {
    let a = parse(">1\nATCG\n>2\nTTAA").unwrap().0;
    for f in [Format::Msf, Format::Clustal] {
        assert_eq!(parse(&encode(&a, f).unwrap()).unwrap().0, a);
    }
}
#[test]
fn quoted_info_and_newick() {
    let a = parse("; complete 'text'; note\nIsle of Skye\nTTAT\n;\nBen's reef\nTTGG")
        .unwrap()
        .0;
    assert_eq!(parse(&encode(&a, Format::Nexus).unwrap()).unwrap().0, a);
    let n = tree::join(&a).unwrap();
    assert_eq!(tree::parse(&n.newick()).unwrap(), n);
    assert!(encode(&a, Format::Phylip).is_err());
}

#[test]
fn configurable_consensus_has_stable_ties_and_explicit_gaps() {
    use seaview::consensus::Consensus;
    let mut a = parse(">a\nAA-GU-C\n>b\nG--AU-\n>c\nA--CU-").unwrap().0;
    a.protein = false;
    let mut c = Consensus::default();
    assert_eq!(a.consensus_row(&[0, 1, 2], c).text(), "AA-NU-C");
    c.count_gaps = true;
    assert_eq!(a.consensus_row(&[0, 1, 2], c).text(), "A--NU-C");
    c.threshold = 70;
    assert_eq!(a.consensus_row(&[0, 1, 2], c).text(), "NN-NU-C");
    c.count_gaps = false;
    c.iupac = true;
    assert_eq!(a.consensus_row(&[0, 1, 2], c).text(), "RA-VU-C");
    assert_eq!(a.consensus_row(&[2, 1, 0], c).text(), "RA-VU-C");
    assert_eq!(a.consensus_row(&[0, 1], c).text(), "RA-RU-C");
    let p = parse(">a\nDFV\n>b\nDPV").unwrap().0;
    assert_eq!(p.consensus_row(&[0, 1], c).text(), "DXV");
}

#[test]
fn full_fasta_header_mode_roundtrips_and_does_not_change_cli_default() {
    use seaview::formats::{encode_with_headers, parse_with_headers};
    let raw = ">North Sea A\nATC\n>North Sea B\nACG\n";
    let (default, _) = parse(raw).unwrap();
    assert_eq!(default.rows[0].name, "North");
    assert_eq!(default.rows[0].note, "Sea A");
    let (full, fmt) = parse_with_headers(raw, true).unwrap();
    assert_eq!(full.rows[0].name, "North Sea A");
    assert!(full.rows[0].note.is_empty());
    assert_eq!(encode_with_headers(&full, fmt, true).unwrap(), raw);
    assert!(encode_with_headers(&full, Format::Phylip, true).is_err());
}

#[test]
fn ambiguity_rich_iupac_files_can_use_nucleotide_palettes() {
    assert!(!parse(">dna\nACGTRYSWKMBDHVN").unwrap().0.protein);
    assert!(!parse(">rna\nacguryswkmbdhvn").unwrap().0.protein);
    assert!(parse(">protein\nMACGTRYSWKMBDHVNPE").unwrap().0.protein);
    assert!(parse(">peptide\nMKWV").unwrap().0.protein);
}

#[test]
fn counted_gap_ties_are_unresolved() {
    use seaview::consensus::Consensus;
    let mut c = Consensus {
        threshold: 50,
        count_gaps: true,
        iupac: false,
    };
    let mut a = parse(">a\nATR\n>b\nAUR\n>c\n---\n>d\n-T-").unwrap().0;
    a.protein = false;
    assert_eq!(a.consensus_row(&[0, 1, 2, 3], c).text(), "NT-");
    c.iupac = true;
    assert_eq!(a.consensus_row(&[0, 1, 2, 3], c).text(), "NTN");
    a.protein = true;
    assert_eq!(a.consensus_row(&[0, 1, 2, 3], c).text(), "XTX");
}
