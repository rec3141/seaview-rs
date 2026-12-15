use seaview::{
    formats::parse,
    inference::{Config, Method, Model, distance, infer, infer_with},
};
const MATRIX: &str = ">first
ACGTACGTACGTACGTACGTACGTACGTACGTACGTACGTACGTACGT
>second
ACGTACGTACGTACGTACGTACGTACGTACGTACGTACGTACGTACGA
>third
GCGTACATGCGTACATGCGTACATGCGTACATGCGTACATGCGTACAT
>fourth
GCGTACATGCGTACATGCGTACATGCGTACATGCGTACATGCGTACAA
>fifth
GCGTTCATGCGTACATGCGTTCATGCGTACATGCGTTCATGCGTACAT";
#[test]
fn models_and_saturation() {
    let a = parse(">a\nACGTACGTACGTACGT\n>b\nGCGTACGTACGTACGT\n>c\nTGCATGCATGCATGCA")
        .unwrap()
        .0;
    let d = |m| distance(&a.rows[0], &a.rows[1], false, m).unwrap();
    assert_eq!(d(Model::Observed), 1. / 16.);
    assert!((d(Model::K2P) + 0.5 * 0.875f64.ln()).abs() < 1e-12);
    assert!((d(Model::JC69) + 0.75 * (11f64 / 12.).ln()).abs() < 1e-12);
    for &model in Model::available(false) {
        assert!(d(model) > 0.);
        assert!((d(model) - distance(&a.rows[1], &a.rows[0], false, model).unwrap()).abs() < 1e-10);
    }
    assert!(distance(&a.rows[0], &a.rows[2], false, Model::JC69).is_err());
    for &model in Model::available(true) {
        assert!(distance(&a.rows[0], &a.rows[1], true, model).unwrap() > 0.)
    }
}
#[test]
fn inference_and_support() {
    let a = parse(MATRIX).unwrap().0;
    for method in [Method::NeighborJoining, Method::BioNJ, Method::Parsimony] {
        let cfg = Config {
            method,
            replicates: 20,
            ..Default::default()
        };
        let t = infer(&a, cfg).unwrap();
        assert_eq!(t, infer(&a, cfg).unwrap());
        assert_eq!(t.leaves(), 5);
        assert!(t.newick().contains("100.0"), "{}", t.newick());
        assert!(infer_with(&a, cfg, |_| false).is_err());
        assert!(
            infer(
                &a,
                Config {
                    transfer: true,
                    ..cfg
                }
            )
            .unwrap()
            .newick()
            .contains("100.0")
        );
    }
}
#[test]
#[ignore = "requires PhyML"]
fn phyml_ids() {
    let mut a = parse(MATRIX).unwrap().0;
    for (i, r) in a.rows.iter_mut().enumerate() {
        r.name = format!("{} One, two & three: 'β' [{i}]", "taxon".repeat(200));
    }
    let tree = infer(
        &a,
        Config {
            method: Method::PhyML,
            ml_model: "JC69",
            ..Default::default()
        },
    )
    .unwrap();
    let saved = seaview::tree::parse(&tree.newick()).unwrap();
    for row in &a.rows {
        assert!(saved.tips().contains(&row.name.as_str()))
    }
    assert_eq!(tree.leaves(), 5);
}

#[test]
fn complete_sites_and_ambiguous_data() {
    let a = parse(">one\nA-N\n>two\n-CN").unwrap().0;
    assert!(
        infer(
            &a,
            Config {
                complete: true,
                ..Default::default()
            }
        )
        .is_err()
    );
    assert!(infer(&a, Default::default()).is_err());
    let a = parse(">one\nAT-G\n>two\nGTCG\n>three\nCTTG").unwrap().0;
    let expected = a.select_data(&[0, 1, 2], &[0, 1, 3]);
    assert_eq!(
        infer(
            &a,
            Config {
                complete: true,
                ..Default::default()
            }
        )
        .unwrap(),
        infer(&expected, Default::default()).unwrap()
    );
}
#[test]
fn bionj_additive_distances() {
    let a = parse(">a\nAAAAAAAAAA\n>b\nGAAAAAAAAA\n>c\nAACCCTTTTT\n>d\nAACCCTTTTG")
        .unwrap()
        .0;
    let inferred = infer(
        &a,
        Config {
            method: Method::BioNJ,
            ..Default::default()
        },
    )
    .unwrap();
    fn lengths(n: &seaview::tree::Node, left: &str, right: &str) -> f64 {
        let mut sum = 0.;
        for child in &n.children {
            let tips = child.tips();
            if tips.contains(&left) != tips.contains(&right) {
                sum += child.length.unwrap()
            }
            sum += lengths(child, left, right);
        }
        sum
    }
    for i in 0..4 {
        for j in 0..i {
            let x = &a.rows[i];
            let y = &a.rows[j];
            assert!(
                (lengths(&inferred, &x.name, &y.name)
                    - distance(x, y, false, Model::Observed).unwrap())
                .abs()
                    < 1e-10
            );
        }
    }
}

#[test]
fn row_limits_are_shared_by_dialog_and_inference() {
    use seaview::inference::{Config, Method};
    let mut c = Config::default();
    assert!(c.validate_rows(2).is_ok());
    assert!(c.validate_rows(501).is_err());
    c.replicates = 100;
    assert!(c.validate_rows(3).is_err());
    assert!(c.validate_rows(4).is_ok());
    c.replicates = 0;
    c.method = Method::PhyML;
    assert!(c.validate_rows(1).unwrap_err().contains("four"));
    assert!(c.validate_rows(3).is_err());
    assert!(c.validate_rows(4).is_ok());
    c.method = Method::Parsimony;
    assert!(c.validate_rows(100).is_ok());
    assert!(c.validate_rows(101).is_err());
}
