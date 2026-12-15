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
