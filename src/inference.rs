//! Tree inference works on a private alignment copy. Only validated results enter the editor.
use crate::{
    Alignment, Result, Row,
    tree::{self, Node},
};
use rand::{Rng, SeedableRng, rngs::StdRng};
use std::{
    collections::{HashMap, HashSet},
    fmt::Write,
    path::PathBuf,
    process::Command,
};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    #[default]
    NeighborJoining,
    BioNJ,
    Parsimony,
    PhyML,
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    #[default]
    Observed,
    JC69,
    K2P,
    HKY,
    LogDet,
    Poisson,
    Kimura,
}
impl Model {
    pub fn available(protein: bool) -> &'static [Model] {
        use Model::*;
        if protein {
            &[Observed, Poisson, Kimura]
        } else {
            &[Observed, JC69, K2P, HKY, LogDet]
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub method: Method,
    pub model: Model,
    pub replicates: usize,
    pub seed: u64,
    pub transfer: bool,
    pub complete: bool,
    pub ml_model: &'static str,
    pub alrt: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            method: Method::NeighborJoining,
            model: Model::Observed,
            replicates: 0,
            seed: 1,
            transfer: false,
            complete: false,
            ml_model: "",
            alrt: false,
        }
    }
}
impl Config {
    pub fn title(self) -> String {
        let mut name = match self.method {
            Method::NeighborJoining => format!("Neighbor joining · {:?}", self.model),
            Method::BioNJ => format!("BioNJ · {:?}", self.model),
            Method::Parsimony => "Fitch parsimony".into(),
            Method::PhyML => format!("PhyML · {}", self.ml_model),
        };
        if self.replicates > 0 {
            write!(
                name,
                " · {} {} replicates",
                self.replicates,
                if self.transfer { "TBE" } else { "bootstrap" }
            )
            .unwrap()
        }
        name
    }
}
fn determinant(mut m: [[f64; 4]; 4]) -> f64 {
    let mut d = 1.;
    for i in 0..4 {
        let p = (i..4)
            .max_by(|&a, &b| m[a][i].abs().total_cmp(&m[b][i].abs()))
            .unwrap();
        if i != p {
            d = -d;
            m.swap(i, p)
        }
        if m[i][i] == 0. {
            return 0.;
        }
        d *= m[i][i];
        for j in i + 1..4 {
            let factor = m[j][i] / m[i][i];
            let pivot = m[i];
            for (x, y) in m[j].iter_mut().zip(pivot).skip(i) {
                *x -= factor * y
            }
        }
    }
    d
}
fn hky([a, c, g, t]: [f64; 4], p1: f64, p2: f64, q: f64) -> f64 {
    let (r, y) = (a + g, c + t);
    let cc = 1. - q / (2. * r * y);
    let ee = 1. - q / (2. * r) - r * p1 / (2. * a * g);
    let ff = 1. - q / (2. * y) - y * p2 / (2. * c * t);
    let x = (y * cc.ln() - ee.ln()) / r;
    let z = (r * cc.ln() - ff.ln()) / y;
    // SeaView's HKY estimator weights the two transition classes by their sampling covariance.
    let delta = (1. / ee - 1. / cc) / (2. * r * r);
    let eps = 1. / (2. * ee * a * g);
    let ksi = (1. / ff - 1. / cc) / (2. * y * y);
    let eta = 1. / (2. * ff * c * t);
    let nu = 1. / (2. * r * y * cc);
    let var1 = delta * delta * q + eps * eps * p1 - (delta * q + eps * p1).powi(2);
    let var2 = ksi * ksi * q + eta * eta * p2 - (ksi * q + eta * p2).powi(2);
    let cov = delta * ksi * q - (delta * q + eps * p1) * (ksi * q + eta * p2);
    let diff = nu * q * ((delta - ksi) * (1. - q) + eta * p2 - eps * p1);
    let den = var1 + var2 - 2. * cov;
    // An unobserved transition class has zero empirical variance. Pool by frequency in that case.
    let w = if p1 == 0. || p2 == 0. {
        a * g / (a * g + c * t)
    } else if den.abs() < 1e-15 {
        0.5
    } else {
        (var2 - cov + r * y * diff / (a * g + c * t)) / den
    };
    2. * (a * g + c * t) * (w * x + (1. - w) * z) - 2. * r * y * cc.ln()
}
fn alphabet(protein: bool) -> &'static [u8] {
    if protein {
        b"ACDEFGHIKLMNPQRSTVWY"
    } else {
        b"ACGT"
    }
}
fn normalize(c: u8, protein: bool) -> u8 {
    if !protein && c == b'U' { b'T' } else { c }
}
pub fn distance(x: &Row, y: &Row, protein: bool, model: Model) -> Result<f64> {
    use Model::*;
    if !Model::available(protein).contains(&model) {
        return Err("Distance model does not match this sequence type".into());
    }
    let valid = alphabet(protein);
    let mut pairs = [[0.; 4]; 4];
    let mut count = 0.;
    let mut diff = 0.;
    for k in 0..x.seq.len().min(y.seq.len()) {
        let (a, b) = (normalize(x.at(k), protein), normalize(y.at(k), protein));
        if !valid.contains(&a) || !valid.contains(&b) {
            continue;
        }
        count += 1.;
        if a != b {
            diff += 1.
        }
        if matches!(model, K2P | HKY | LogDet) {
            let pos = |c| valid.iter().position(|&v| v == c).unwrap();
            pairs[pos(a)][pos(b)] += 1.;
        }
    }
    if count == 0. {
        return Err(format!("No comparable sites for {} and {}", x.name, y.name));
    }
    if diff == 0. {
        return Ok(0.);
    }
    let p: f64 = diff / count;
    for row in &mut pairs {
        for v in row {
            *v /= count
        }
    }
    let p1 = pairs[0][2] + pairs[2][0];
    let p2 = pairs[1][3] + pairs[3][1];
    let q = p - p1 - p2;
    let rows = pairs.map(|r| r.iter().sum::<f64>());
    let cols: [f64; 4] = std::array::from_fn(|i| pairs.iter().map(|r| r[i]).sum());
    let d = match model {
        Observed => p,
        JC69 => -0.75 * (1. - 4. * p / 3.).ln(),
        K2P => -0.5 * (1. - 2. * (p1 + p2) - q).ln() - 0.25 * (1. - 2. * q).ln(),
        HKY => hky(
            std::array::from_fn(|i| 0.5 * (rows[i] + cols[i])),
            p1,
            p2,
            q,
        ),
        LogDet => {
            -0.25
                * (determinant(pairs)
                    / (rows.iter().product::<f64>() * cols.iter().product::<f64>()).sqrt())
                .ln()
        }
        Poisson => -(1. - p).ln(),
        Kimura => -(1. - p - 0.2 * p * p).ln(),
    };
    if !d.is_finite() || d < -1e-10 {
        return Err(format!(
            "{model:?} is undefined for {} and {}. Check composition or saturation.",
            x.name, y.name
        ));
    }
    Ok(d.max(0.))
}
pub fn matrix(a: &Alignment, model: Model) -> Result<Vec<Vec<f64>>> {
    let n = a.rows.len();
    if !(2..=500).contains(&n) {
        return Err("Choose 2 to 500 sequences".into());
    }
    let mut d = vec![vec![0.; n]; n];
    for (i, row) in a.rows.iter().enumerate() {
        for (j, other) in a.rows[..i].iter().enumerate() {
            let x = distance(row, other, a.protein, model)?;
            d[i][j] = x;
            d[j][i] = x
        }
    }
    Ok(d)
}

fn parsimony(a: &Alignment) -> Result<Node> {
    if a.rows.len() > 100 {
        return Err("Select at most 100 rows for stepwise parsimony".into());
    }
    let valid = alphabet(a.protein);
    let width = a.width();
    let states: Vec<Vec<u32>> = a
        .rows
        .iter()
        .map(|r| {
            (0..width)
                .map(|j| {
                    let c = normalize(r.at(j), a.protein);
                    valid
                        .iter()
                        .position(|&x| x == c)
                        .map_or(u32::MAX, |i| 1 << i)
                })
                .collect()
        })
        .collect();
    // Leaves are row indices. Each internal vertex refers to two earlier vertices.
    let n = a.rows.len();
    let score = |links: &[(usize, usize)], bound: usize| {
        let mut cost = 0usize;
        let mut values = vec![0; 2 * n];
        for j in 0..states[0].len() {
            if cost >= bound {
                return cost;
            }
            for (i, row) in states.iter().enumerate().take(links.len() + 1) {
                values[i] = row[j]
            }
            for (k, &(x, y)) in links.iter().enumerate() {
                let shared = values[x] & values[y];
                values[n + k] = if shared == 0 {
                    cost += 1;
                    values[x] | values[y]
                } else {
                    shared
                }
            }
        }
        cost
    };
    let mut links = vec![(0, 1)];
    for i in 2..n {
        let mut best = None;
        let mut min = usize::MAX;
        for j in 0..links.len() {
            for second in [false, true] {
                let mut proposal = links.clone();
                let (x, y) = links[j];
                proposal.insert(j, (if second { y } else { x }, i));
                for (u, v) in &mut proposal[j + 1..] {
                    if *u >= n + j {
                        *u += 1
                    }
                    if *v >= n + j {
                        *v += 1
                    }
                }
                if second {
                    proposal[j + 1].1 = n + j
                } else {
                    proposal[j + 1].0 = n + j
                }
                let s = score(&proposal, min);
                if s < min {
                    min = s;
                    best = Some(proposal)
                }
            }
        }
        links = best.unwrap();
    }
    let mut nodes: Vec<_> = a
        .rows
        .iter()
        .map(|r| Some(Node::leaf(r.name.clone())))
        .collect();
    for (x, y) in links {
        let children = vec![nodes[x].take().unwrap(), nodes[y].take().unwrap()];
        nodes.push(Some(Node {
            label: String::new(),
            length: None,
            children,
        }));
    }
    Ok(nodes.pop().unwrap().unwrap())
}

fn phyml(a: &Alignment, c: Config) -> Result<Node> {
    if a.rows.len() < 4 {
        return Err("PhyML requires at least four sequences".into());
    }
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let width = a.width();
    let mut input = format!("{} {width}\n", a.rows.len());
    let mut labels = std::collections::BTreeMap::new();
    for (i, r) in a.rows.iter().enumerate() {
        let id = format!("sv{i}");
        labels.insert(id.clone(), r.name.clone());
        let seq: String = (0..width)
            .map(|j| normalize(r.at(j), a.protein) as char)
            .collect();
        writeln!(input, "{id}  {seq}").unwrap()
    }
    std::fs::write(dir.path().join("input.phy"), input).map_err(|e| e.to_string())?;
    let binary = ["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin"]
        .map(|p| PathBuf::from(p).join("phyml"))
        .into_iter()
        .find(|p| p.is_file())
        .unwrap_or_else(|| "phyml".into());
    let model = if c.ml_model.is_empty() {
        if a.protein { "LG" } else { "HKY85" }
    } else {
        c.ml_model
    };
    let out = Command::new(binary)
        .current_dir(dir.path())
        .env("PHYMLCPUS", "1")
        .env("PHYMLMPI", "no")
        .args([
            "-i",
            "input.phy",
            "-d",
            if a.protein { "aa" } else { "nt" },
            "-m",
            model,
            "-b",
            if c.alrt && c.replicates == 0 {
                "-4"
            } else {
                "0"
            },
            "--quiet",
            "--no_memory_check",
        ])
        .output()
        .map_err(|e| format!("Install PhyML and check its location. {e}"))?;
    let path = ["input.phy_phyml_tree.txt", "input.phy_phyml_tree"]
        .map(|f| dir.path().join(f))
        .into_iter()
        .find(|p| p.exists());
    if !out.status.success() || path.is_none() {
        let msg = format!(
            "{} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        return Err(format!(
            "PhyML failed — {}",
            msg.chars()
                .skip(msg.chars().count().saturating_sub(420))
                .collect::<String>()
        ));
    }
    let mut root =
        tree::parse(&std::fs::read_to_string(path.unwrap()).map_err(|e| e.to_string())?)?;
    if root.leaves() != labels.len() || root.tips().iter().any(|&s| !labels.contains_key(s)) {
        return Err("Unexpected PhyML taxa".into());
    }
    root.rename_leaves(&labels);
    a.tree_order(&root)?;
    Ok(root)
}

type Split = Vec<u64>;
fn count(s: &Split) -> usize {
    s.iter().map(|x| x.count_ones() as usize).sum()
}
fn canonical(mut x: Split, n: usize) -> Split {
    if x[0] & 1 != 0 {
        for b in &mut x {
            *b = !*b
        }
        if !n.is_multiple_of(64) {
            *x.last_mut().unwrap() &= (1u64 << (n % 64)) - 1
        }
    }
    x
}
fn splits(root: &Node, ids: &HashMap<&str, usize>) -> HashSet<Split> {
    fn collect(t: &Node, ids: &HashMap<&str, usize>, out: &mut HashSet<Split>) -> Split {
        let n = ids.len();
        let mut side = vec![0; n.div_ceil(64)];
        if t.children.is_empty() {
            let j = ids[t.label.as_str()];
            side[j / 64] |= 1 << (j % 64)
        }
        for c in &t.children {
            let child = collect(c, ids, out);
            for (x, y) in side.iter_mut().zip(child) {
                *x |= y
            }
        }
        if (2..=n - 2).contains(&count(&side)) {
            out.insert(canonical(side.clone(), n));
        }
        side
    }
    let mut out = HashSet::new();
    collect(root, ids, &mut out);
    out
}
fn support(reference: &Split, sample: &HashSet<Split>, n: usize, transfer: bool) -> f64 {
    if sample.contains(reference) {
        return 1.;
    }
    if !transfer {
        return 0.;
    }
    let size = count(reference);
    let limit = size.min(n - size) - 1;
    let mut best = limit;
    for other in sample {
        let diff = reference
            .iter()
            .zip(other)
            .map(|(x, y)| (x ^ y).count_ones() as usize)
            .sum::<usize>();
        best = best.min(diff.min(n - diff));
    }
    1. - best as f64 / limit as f64
}
fn label(
    node: &mut Node,
    ids: &HashMap<&str, usize>,
    values: &HashMap<Split, f64>,
    replicates: usize,
) -> Split {
    let n = ids.len();
    let mut set = vec![0; n.div_ceil(64)];
    if node.children.is_empty() {
        let i = ids[node.label.as_str()];
        set[i / 64] |= 1 << (i % 64)
    }
    for c in &mut node.children {
        let sub = label(c, ids, values, replicates);
        for (x, y) in set.iter_mut().zip(sub) {
            *x |= y
        }
    }
    if let Some(v) = values.get(&canonical(set.clone(), n)) {
        node.label = format!("{:.1}", v * 100. / replicates as f64)
    }
    set
}
fn build(a: &Alignment, c: Config) -> Result<Node> {
    match c.method {
        Method::NeighborJoining | Method::BioNJ => Ok(tree::cluster(
            a,
            matrix(a, c.model)?,
            c.method == Method::BioNJ,
        )),
        Method::Parsimony => parsimony(a),
        Method::PhyML => phyml(a, c),
    }
}
pub fn infer(a: &Alignment, c: Config) -> Result<Node> {
    infer_with(a, c, |_| true)
}
pub fn infer_with(a: &Alignment, c: Config, progress: impl Fn(usize) -> bool) -> Result<Node> {
    let n = a.rows.len();
    if !(2..=500).contains(&n) {
        return Err("Choose 2 to 500 sequences".into());
    }
    if c.replicates > 10000 || c.replicates > 0 && n < 4 {
        return Err("Bootstrap requires at least four rows and at most 10,000 replicates".into());
    }
    let ids: HashMap<_, _> = a
        .rows
        .iter()
        .enumerate()
        .map(|(i, r)| (r.name.as_str(), i))
        .collect();
    if ids.len() != n {
        return Err("Give each row a unique name before tree inference".into());
    }
    let valid = alphabet(a.protein);
    let complete;
    let data = if c.complete {
        let keep: Vec<_> = (0..a.width())
            .filter(|&j| {
                a.rows
                    .iter()
                    .all(|r| valid.contains(&normalize(r.at(j), a.protein)))
            })
            .collect();
        if keep.is_empty() {
            return Err("No complete columns".into());
        }
        complete = a.select_data(&(0..n).collect::<Vec<_>>(), &keep);
        &complete
    } else {
        a
    };
    let mut tree = build(data, c)?;
    if c.replicates == 0 {
        return Ok(tree);
    }
    let mut totals: HashMap<_, _> = splits(&tree, &ids).into_iter().map(|s| (s, 0.)).collect();
    let mut rng = StdRng::seed_from_u64(c.seed);
    let mut sample = data.clone();
    let width = data.width();
    for rep in 0..c.replicates {
        if !progress(rep) {
            return Err("Analysis canceled".into());
        }
        let columns: Vec<_> = (0..width).map(|_| rng.random_range(0..width)).collect();
        for (r, original) in sample.rows.iter_mut().zip(&data.rows) {
            r.seq = columns.iter().map(|&j| original.at(j)).collect()
        }
        let t = build(&sample, c).map_err(|e| format!("Replicate {} failed — {e}", rep + 1))?;
        let observed = splits(&t, &ids);
        for (split, value) in &mut totals {
            *value += support(split, &observed, n, c.transfer)
        }
    }
    label(&mut tree, &ids, &totals, c.replicates);
    Ok(tree)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complementary_splits_and_transfer() {
        let id = HashMap::from([("a", 0), ("b", 1), ("c", 2), ("d", 3), ("e", 4), ("f", 5)]);
        let first = splits(&tree::parse("((a,b,c),(d,e,f));").unwrap(), &id);
        assert_eq!(first.len(), 1);
        let s = first.iter().next().unwrap();
        let near = splits(&tree::parse("((a,b),(c,d,e,f));").unwrap(), &id);
        assert_eq!(support(s, &near, 6, false), 0.);
        assert_eq!(support(s, &near, 6, true), 0.5);
        assert_eq!(support(s, &first, 6, true), 1.);
    }
}
