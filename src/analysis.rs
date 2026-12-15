use crate::{Alignment, Result, metadata::remap};
use std::{collections::HashSet, fmt::Write};

impl Alignment {
    pub fn concatenate(&mut self, mut other: Self, label: &str) -> Result<()> {
        if self.protein != other.protein {
            return Err("Both documents must have the same sequence type".into());
        }
        for a in [&*self, &other] {
            let mut seen = HashSet::new();
            if a.rows.iter().any(|r| !seen.insert(&r.name)) {
                return Err("Concatenation requires unique names".into());
            }
        }
        let left = self.width();
        let right = other.width();
        let mut order = vec![None; self.rows.len()];
        for r in &mut self.rows {
            r.seq.resize(left, b'-');
            r.seq.resize(left + right, b'?')
        }
        for (i, mut r) in other.rows.into_iter().enumerate() {
            r.seq.resize(right, b'-');
            if let Some(j) = self.rows.iter().position(|x| x.name == r.name) {
                order[j] = Some(i);
                let row = &mut self.rows[j];
                row.seq[left..].copy_from_slice(&r.seq);
                if !r.note.is_empty() {
                    if !row.note.is_empty() {
                        row.note.push('\n')
                    }
                    row.note.push_str(&r.note)
                }
            } else {
                r.seq.splice(..0, std::iter::repeat_n(b'?', left));
                self.rows.push(r);
                order.push(Some(i));
            }
        }
        let m = &mut self.meta;
        remap(&mut other.meta.groups, &order);
        for (key, v) in other.meta.groups {
            let g = m.groups.entry(key).or_default();
            g.extend(v);
            g.sort_unstable();
            g.dedup()
        }
        for (key, v) in other.meta.sites {
            m.sites
                .entry(key)
                .or_default()
                .extend(v.into_iter().map(|j| j + left))
        }
        let mut key = label.to_string();
        while m.sites.contains_key(&key) {
            key.push('_')
        }
        m.sites.insert(key, (left..left + right).collect());
        for (key, text) in other.meta.tracks {
            let t = m.tracks.entry(key).or_default();
            t.extend(std::iter::repeat_n(
                ' ',
                left.saturating_sub(t.chars().count()),
            ));
            t.push_str(&text);
        }
        if !other.meta.header.is_empty() {
            if !m.header.is_empty() {
                m.header.push('\n')
            }
            m.header.push_str(&other.meta.header)
        }
        m.trees.extend(other.meta.trees);
        Ok(())
    }

    pub fn report(&self) -> String {
        let valid = |c: u8| {
            if self.protein {
                b"ACDEFGHIKLMNPQRSTVWY".contains(&c)
            } else {
                b"ACGT".contains(&c)
            }
        };
        let at = |i: usize, j| match self.rows[i].at(j) {
            b'U' if !self.protein => b'T',
            b => b,
        };
        let mut info = 0;
        let mut variable = 0;
        let mut complete = 0;
        let n = self.rows.len();
        let w = self.width();
        for j in 0..w {
            let mut counts = [0usize; 128];
            let mut total = 0;
            for i in 0..n {
                let b = at(i, j);
                if valid(b) {
                    counts[b as usize] += 1;
                    total += 1
                }
            }
            if total == n {
                complete += 1
            }
            if counts.iter().filter(|&&x| x > 0).count() > 1 {
                variable += 1
            }
            if counts.iter().filter(|&&x| x >= 2).count() > 1 {
                info += 1
            }
        }
        let mut s = format!(
            "Sequences\t{n}\nSites\t{w}\nComplete\t{complete}\nVariable\t{variable}\nParsimony informative\t{info}\n\nName\tCalled\tGaps\tUnknown"
        );
        if !self.protein {
            s.push_str("\tGC %")
        }
        s.push('\n');
        for (i, r) in self.rows.iter().enumerate() {
            let mut gc = 0;
            let mut count = 0;
            let mut gaps = 0;
            for j in 0..w {
                let c = at(i, j);
                if valid(c) {
                    count += 1
                }
                if c == b'-' {
                    gaps += 1
                }
                if matches!(c, b'G' | b'C') {
                    gc += 1
                }
            }
            write!(s, "{}\t{count}\t{gaps}\t{}", r.name, w - count - gaps).unwrap();
            if !self.protein {
                write!(s, "\t{}", percent(gc, count)).unwrap()
            }
            s.push('\n')
        }
        if n > 500 {
            s.push_str("\nSelect up to 500 rows for pairwise statistics.\n");
            return s;
        }
        s.push_str("\nA\tB\tCompared\tIdentity %");
        if !self.protein {
            s.push_str("\tTransitions\tTransversions")
        }
        s.push('\n');
        for i in 0..n {
            for k in 0..i {
                let (mut count, mut equal, mut ts) = (0, 0, 0);
                for j in 0..w {
                    let (x, y) = (at(i, j), at(k, j));
                    if !valid(x) || !valid(y) {
                        continue;
                    }
                    count += 1;
                    if x == y {
                        equal += 1
                    } else if b"AG".contains(&x) == b"AG".contains(&y) {
                        ts += 1
                    }
                }
                write!(
                    s,
                    "{}\t{}\t{count}\t{}",
                    self.rows[k].name,
                    self.rows[i].name,
                    percent(equal, count)
                )
                .unwrap();
                if !self.protein {
                    write!(s, "\t{ts}\t{}", count - equal - ts).unwrap()
                }
                s.push('\n');
            }
        }
        s
    }
}
fn percent(a: usize, b: usize) -> String {
    if b == 0 {
        "NA".into()
    } else {
        format!("{:.2}", 100. * a as f64 / b as f64)
    }
}
