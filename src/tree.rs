use crate::{Alignment, Result};
use std::fmt::Write;

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub label: String,
    pub length: Option<f64>,
    pub children: Vec<Node>,
}
impl Node {
    pub fn rename_leaves(&mut self, names: &std::collections::BTreeMap<String, String>) {
        if self.children.is_empty()
            && let Some(new) = names.get(&self.label)
        {
            self.label.clone_from(new)
        }
        for child in &mut self.children {
            child.rename_leaves(names)
        }
    }
    pub(crate) fn leaf(label: String) -> Self {
        Self {
            label,
            length: None,
            children: vec![],
        }
    }
    pub fn newick(&self) -> String {
        fn write(n: &Node, out: &mut String) {
            if !n.children.is_empty() {
                out.push('(');
                for (i, child) in n.children.iter().enumerate() {
                    if i > 0 {
                        out.push(',')
                    }
                    write(child, out);
                }
                out.push(')');
            }
            if n.label
                .contains(|c: char| c.is_whitespace() || "()[]:;,'".contains(c))
            {
                write!(out, "'{}'", n.label.replace('\'', "''")).unwrap();
            } else {
                out.push_str(&n.label);
            }
            if let Some(d) = n.length {
                write!(out, ":{d}").unwrap();
            }
        }
        let mut out = String::new();
        write(self, &mut out);
        out.push_str(";\n");
        out
    }
    pub fn leaves(&self) -> usize {
        if self.children.is_empty() {
            1
        } else {
            self.children.iter().map(Self::leaves).sum()
        }
    }
    pub fn height(&self, scaled: bool) -> f32 {
        self.children
            .iter()
            .map(|c| c.edge(scaled) + c.height(scaled))
            .fold(0., f32::max)
    }
    pub fn edge(&self, scaled: bool) -> f32 {
        if scaled {
            self.length.unwrap_or(1.).max(0.) as f32
        } else {
            1.
        }
    }
    pub fn flip(&mut self, path: &[usize]) {
        let mut node = self;
        for &i in path {
            node = &mut node.children[i];
        }
        node.children.reverse();
    }
}

struct Parser<'a>(&'a str);
impl Parser<'_> {
    fn skip(&mut self) -> Result<()> {
        self.0 = self.0.trim_start();
        while self.0.starts_with('[') {
            self.0 = self
                .0
                .split_once(']')
                .ok_or("Unclosed Newick comment")?
                .1
                .trim_start();
        }
        Ok(())
    }
    fn eat(&mut self, c: char) -> bool {
        if let Some(s) = self.0.strip_prefix(c) {
            self.0 = s;
            true
        } else {
            false
        }
    }
    fn token(&mut self) -> String {
        let i = self
            .0
            .find(|c: char| "(),:;[]".contains(c))
            .unwrap_or(self.0.len());
        let (tok, tail) = self.0.split_at(i);
        self.0 = tail;
        tok.trim().into()
    }
    fn subtree(&mut self, depth: usize) -> Result<Node> {
        if depth > 512 {
            return Err("Tree exceeds the display depth limit".into());
        }
        self.skip()?;
        let mut n = Node::leaf(String::new());
        if self.eat('(') {
            loop {
                n.children.push(self.subtree(depth + 1)?);
                if self.eat(')') {
                    break;
                }
                if !self.eat(',') {
                    return Err("Expected comma or closing parenthesis".into());
                }
            }
        }
        self.skip()?;
        if self.eat('\'') {
            loop {
                let (label, s) = self.0.split_once('\'').ok_or("Unclosed Newick label")?;
                self.0 = s;
                n.label.push_str(label);
                if !self.eat('\'') {
                    break;
                }
                n.label.push('\'');
            }
        } else {
            n.label = self.token();
        }
        if n.label.is_empty() && n.children.is_empty() {
            return Err("Missing leaf label".into());
        }
        self.skip()?;
        if self.eat(':') {
            self.skip()?;
            n.length = Some(
                self.token()
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite() && v.abs() < 1e30)
                    .ok_or("Invalid branch length")?,
            );
            self.skip()?;
        }
        Ok(n)
    }
}
pub fn parse(input: &str) -> Result<Node> {
    let mut p = Parser(input);
    let root = p.subtree(0)?;
    if !p.eat(';') || !p.0.trim().is_empty() {
        return Err("Expected one semicolon-terminated Newick tree".into());
    }
    Ok(root)
}

/// Neighbor joining with pairwise deletion and uncorrected p-distances.
pub fn join(a: &Alignment) -> Result<Node> {
    crate::inference::infer(a, Default::default())
}
pub(crate) fn cluster(a: &Alignment, mut d: Vec<Vec<f64>>, bio: bool) -> Node {
    let mut nodes: Vec<_> = a.rows.iter().map(|r| Node::leaf(r.name.clone())).collect();
    let mut variance = d.clone();
    while nodes.len() > 2 {
        let m = nodes.len();
        let sums: Vec<f64> = d.iter().map(|r| r.iter().sum()).collect();
        let factor = (m - 2) as f64;
        let mut best = f64::INFINITY;
        let (mut i, mut j) = (0, 1);
        for u in 0..m {
            for v in u + 1..m {
                let q = factor * d[u][v] - sums[u] - sums[v];
                if q < best {
                    best = q;
                    i = u;
                    j = v;
                }
            }
        }
        let mut b = nodes.remove(j);
        let mut left = Node::leaf(String::new());
        std::mem::swap(&mut left, &mut nodes[i]);
        let limb = (d[i][j] + (sums[i] - sums[j]) / factor) / 2.;
        left.length = Some(limb);
        b.length = Some(d[i][j] - limb);
        nodes[i].children = vec![left, b];
        // BioNJ minimizes the variance of the reduced distances. NJ gives both taxa equal weight.
        let v = variance[i][j];
        let lambda = if bio && v > 0. {
            let delta: f64 = (0..m).map(|k| variance[j][k] - variance[i][k]).sum();
            (0.5 + delta / (2. * factor * v)).clamp(0., 1.)
        } else {
            0.5
        };
        for k in 0..m {
            if k == i || k == j {
                continue;
            }
            d[i][k] = lambda * (d[i][k] - limb) + (1. - lambda) * (d[j][k] - d[i][j] + limb);
            variance[i][k] = lambda * variance[i][k] + (1. - lambda) * variance[j][k]
                - lambda * (1. - lambda) * v;
            variance[k][i] = variance[i][k];
            d[k][i] = d[i][k];
        }
        variance.remove(j);
        for row in &mut variance {
            row.remove(j);
        }
        d.remove(j);
        for row in &mut d {
            row.remove(j);
        }
    }
    for node in &mut nodes {
        node.length = Some(d[0][1] / 2.);
    }
    Node {
        label: String::new(),
        length: None,
        children: nodes,
    }
}

impl Node {
    pub fn at(&self, path: &[usize]) -> Option<&Node> {
        path.iter().try_fold(self, |n, &i| n.children.get(i))
    }
    pub fn tips(&self) -> Vec<&str> {
        fn visit<'a>(n: &'a Node, out: &mut Vec<&'a str>) {
            if n.children.is_empty() {
                out.push(&n.label)
            }
            for c in &n.children {
                visit(c, out)
            }
        }
        let mut out = vec![];
        visit(self, &mut out);
        out
    }
    /// Split the selected edge at its midpoint. Lengths and numeric support follow edges.
    pub fn reroot(&mut self, path: &[usize]) -> Result<()> {
        if path.is_empty() || self.at(path).is_none() {
            return Err("Choose a branch below the root".into());
        }
        let mut current = self.clone();
        let mut above: Option<Node> = None;
        for (step, &i) in path.iter().enumerate() {
            let mut next = current.children.remove(i);
            if let Some(parent) = above.take() {
                current.children.push(parent)
            }
            if current.children.len() == 1 {
                let mut child = current.children.remove(0);
                child.length = match (child.length, next.length) {
                    (Some(x), Some(y)) => Some(x + y),
                    _ => None,
                };
                current = child;
            } else {
                current.length = next.length;
                if current.label.parse::<f64>().is_ok() {
                    current.label.clear()
                }
            }
            if step + 1 == path.len() {
                if current.children.is_empty() && next.children.is_empty()
                    || path.len() == 1 && self.children.len() == 2
                {
                    return Ok(());
                }
                next.length = next.length.map(|l| l / 2.);
                current.length = current.length.zip(next.length).map(|(x, y)| x - y);
                *self = Node {
                    label: String::new(),
                    length: None,
                    children: vec![next, current],
                };
                return Ok(());
            }
            if !next.children.is_empty() && next.label.parse::<f64>().is_ok() {
                if !current.children.is_empty() && current.label.is_empty() {
                    current.label = next.label.clone()
                }
                next.label.clear()
            }
            above = Some(current);
            current = next
        }
        Ok(())
    }
}

impl Alignment {
    pub fn tree_order(&self, tree: &Node) -> Result<Vec<usize>> {
        let mut index = std::collections::HashMap::new();
        for (i, r) in self.rows.iter().enumerate() {
            if index.insert(&r.name[..], i).is_some() {
                return Err("Row names must be unique".into());
            }
        }
        let mut order = vec![];
        for name in tree.tips() {
            order.push(
                index
                    .remove(name)
                    .ok_or_else(|| format!("Missing or duplicate tip — {name}"))?,
            )
        }
        order.extend(
            self.rows
                .iter()
                .enumerate()
                .filter_map(|(i, r)| index.contains_key(&r.name[..]).then_some(i)),
        );
        Ok(order)
    }
}
