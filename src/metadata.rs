//! Alignment coordinates are zero based internally. Both interchange formats count from one.
use crate::{Alignment, Result, formats::Format};
use std::{collections::BTreeMap, fmt::Write, sync::Arc};

pub type Sets = BTreeMap<String, Vec<usize>>;
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Metadata {
    pub sites: Sets,
    pub groups: Sets,
    pub tracks: BTreeMap<String, String>,
    pub header: String,
    pub trees: Vec<(String, String)>,
    pub extra: Vec<(String, String)>,
}
#[derive(Clone, Debug, Default)]
pub struct Source(pub Option<(Format, Arc<str>, char)>);
// The source text is a serialization cache, independent of the editable document.
impl PartialEq for Source {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl Eq for Source {}

pub fn positions(s: &str, n: usize) -> Result<Vec<usize>> {
    let mut out = vec![];
    let number = |x: &str| {
        if x == "." {
            (n > 0).then_some(n)
        } else {
            x.parse::<usize>().ok().filter(|&i| i > 0 && i <= n)
        }
    };
    for part in s
        .split([',', ' ', '\t', '\r', '\n'])
        .filter(|s| !s.is_empty())
    {
        let (r, stride) = part.split_once('\\').unwrap_or((part, "1"));
        let step = stride
            .parse::<usize>()
            .ok()
            .filter(|&x| x > 0)
            .ok_or("Invalid step")?;
        let (lo, hi) = r.split_once('-').unwrap_or((r, r));
        let (lo, hi) = (
            number(lo).ok_or("Position outside alignment")?,
            number(hi).ok_or("Position outside alignment")?,
        );
        if hi < lo {
            return Err("Reversed interval".into());
        }
        out.extend((lo - 1..hi).step_by(step));
    }
    out.sort_unstable();
    out.dedup();
    if out.is_empty() {
        return Err("Choose at least one position".into());
    }
    Ok(out)
}
pub fn intervals(v: &[usize]) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = vec![];
    for &x in v {
        if let Some((_, end)) = out.last_mut()
            && x == *end + 1
        {
            *end = x
        } else {
            out.push((x, x))
        }
    }
    out
}
pub fn ranges(v: &[usize]) -> String {
    intervals(v)
        .iter()
        .map(|(a, b)| {
            if a == b {
                (a + 1).to_string()
            } else {
                format!("{}-{}", a + 1, b + 1)
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
pub fn remap(sets: &mut Sets, order: &[Option<usize>]) {
    sets.retain(|_, v| {
        *v = order
            .iter()
            .enumerate()
            .filter_map(|(i, x)| x.filter(|p| v.binary_search(p).is_ok()).map(|_| i))
            .collect();
        !v.is_empty()
    })
}
impl Metadata {
    pub fn add_tree(&mut self, name: String, tree: String) {
        let mut unique = name.clone();
        let mut suffix = 2;
        while self.trees.iter().any(|(other, _)| *other == unique) {
            unique = format!("{name} ({suffix})");
            suffix += 1;
        }
        self.trees.push((unique, tree));
    }
    pub fn columns(&mut self, order: &[Option<usize>]) {
        remap(&mut self.sites, order);
        for text in self.tracks.values_mut() {
            let chars: Vec<_> = text.chars().collect();
            *text = order
                .iter()
                .map(|p| p.and_then(|i| chars.get(i)).copied().unwrap_or(' '))
                .collect()
        }
    }
    pub fn resize(&mut self, n: usize) {
        self.sites.retain(|_, v| {
            v.retain(|&j| j < n);
            !v.is_empty()
        });
        for t in self.tracks.values_mut() {
            if let Some((i, _)) = t.char_indices().nth(n) {
                t.truncate(i)
            }
        }
    }
    pub fn mase(&self) -> String {
        let mut out = String::new();
        for line in self.header.lines() {
            writeln!(out, ";;{line}").unwrap()
        }
        for (name, text) in &self.tracks {
            writeln!(out, ";;|{name}\n;;{text}\n;;||").unwrap();
        }
        for (name, v) in &self.sites {
            let runs = intervals(v);
            writeln!(out, ";;# of segments={} {name}", runs.len()).unwrap();
            for chunk in runs.chunks(6) {
                out.push_str(";;");
                for (a, b) in chunk {
                    write!(out, " {},{}", a + 1, b + 1).unwrap()
                }
                out.push('\n')
            }
        }
        for (name, v) in &self.groups {
            writeln!(out, ";;@ of species = {} {name}", v.len()).unwrap();
            for chunk in v.chunks(15) {
                writeln!(
                    out,
                    ";; {}",
                    chunk
                        .iter()
                        .map(|x| (x + 1).to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
                .unwrap()
            }
        }
        for (name, tree) in &self.trees {
            writeln!(out, ";;$ {name}\n;;{}", tree.replace('\n', "\n;;")).unwrap()
        }
        out
    }
    pub fn nexus(&self) -> String {
        let q = |s: &str| s.replace('\'', "''");
        let mut out = String::new();
        for block in ["SETS", "SEAVIEW", "TREES"] {
            let mut body = String::new();
            match block {
                "SETS" => {
                    for (key, sets) in [("CHARSET", &self.sites), ("TAXSET", &self.groups)] {
                        for (name, v) in sets {
                            writeln!(body, "  {key} '{}' = {};", q(name), ranges(v)).unwrap()
                        }
                    }
                }
                "SEAVIEW" => {
                    if !self.header.is_empty() {
                        writeln!(body, "  TEXT HEADER TEXT='{}';", q(&self.header)).unwrap()
                    }
                    for (name, text) in &self.tracks {
                        writeln!(body, "  TEXT FOOTER='{}' TEXT='{}';", q(name), q(text)).unwrap()
                    }
                }
                _ => {
                    for (name, tree) in &self.trees {
                        writeln!(body, "  TREE '{}' = {}", q(name), tree).unwrap()
                    }
                }
            }
            if !body.is_empty() {
                writeln!(out, "BEGIN {block};\n{body}END;").unwrap()
            }
        }
        for (block, raw) in self.extra.iter().filter(|(k, _)| !k.is_empty()) {
            if !matches!(block.as_str(), "DATA" | "CHARACTERS") {
                writeln!(out, "BEGIN {block};\n{raw}\nEND;").unwrap()
            }
        }
        out
    }
}

pub fn read_mase(input: &str, a: &mut Alignment) -> Result<()> {
    let n = a.width();
    let m = &mut a.meta;
    let mut lines = input
        .lines()
        .filter_map(|s| s.trim_start().strip_prefix(";;"));
    let mut header = vec![];
    while let Some(line) = lines.next() {
        if let Some(name) = line.strip_prefix('|') {
            let mut text = String::new();
            for l in lines.by_ref() {
                if l == "||" {
                    break;
                }
                text.push_str(l)
            }
            m.tracks.insert(name.trim().into(), text);
        } else if let Some(name) = line.strip_prefix('$') {
            let mut tree = String::new();
            for l in lines.by_ref() {
                tree.push_str(l);
                if tree.trim_end().ends_with(';') {
                    break;
                }
            }
            m.trees.push((name.trim().into(), tree.trim().into()));
        } else if let Some(s) = line
            .strip_prefix("# of segments=")
            .or_else(|| line.strip_prefix("@ of species ="))
        {
            let site = line.starts_with('#');
            let (count, name) = s
                .trim()
                .split_once(char::is_whitespace)
                .ok_or("Missing MASE set name")?;
            let count = count.parse::<usize>().map_err(|_| "Invalid MASE count")?;
            let mut entries = vec![];
            while entries.len() < count {
                let raw = lines.next().ok_or("Incomplete MASE set")?;
                for item in raw.split_whitespace() {
                    entries.push(if site {
                        item.replace(',', "-")
                    } else {
                        item.trim_end_matches(',').into()
                    });
                }
            }
            let v = positions(&entries.join(" "), if site { n } else { a.rows.len() })?;
            (if site { &mut m.sites } else { &mut m.groups }).insert(name.trim().into(), v);
        } else {
            header.push(line)
        }
    }
    m.header = header.join("\n");
    Ok(())
}

fn words(mut text: &str) -> (Vec<String>, Vec<bool>) {
    let mut out = vec![];
    let mut quoted = vec![];
    loop {
        text = text.trim_start_matches(|c: char| c.is_whitespace() || c == '=' || c == ',');
        if text.is_empty() {
            return (out, quoted);
        }
        quoted.push(text.starts_with('\''));
        if let Some(rest) = text.strip_prefix('\'') {
            text = rest;
            let mut word = String::new();
            while let Some((s, tail)) = text.split_once('\'') {
                word.push_str(s);
                text = tail;
                if let Some(tail) = text.strip_prefix('\'') {
                    word.push('\'');
                    text = tail
                } else {
                    break;
                }
            }
            out.push(word)
        } else {
            let n = text
                .find(|c: char| c.is_whitespace() || c == '=' || c == ',')
                .unwrap_or(text.len());
            out.push(text[..n].into());
            text = &text[n..]
        }
    }
}
pub fn read_nexus(input: &str, a: &mut Alignment) {
    let width = a.width();
    let m = &mut a.meta;
    let mut block = String::new();
    let mut other = String::new();
    let mut quoted = false;
    let mut depth = 0;
    let mut comments = vec![];
    let mut comment = 0;
    let mut cmd = String::new();
    let mut start = 6;
    let mut equal = None;
    let mut translations = BTreeMap::new();
    for (i, c) in input.char_indices().skip(6) {
        match c {
            '[' if !quoted => {
                if depth == 0 {
                    comment = i
                }
                depth += 1
            }
            ']' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    comments.push(&input[comment..=i])
                }
            }
            _ if depth > 0 => (),
            '\'' => {
                quoted = !quoted;
                cmd.push(c)
            }
            '=' if !quoted && equal.is_none() => {
                equal = Some(i);
                cmd.push(c)
            }
            ';' if !quoted => {
                let body = equal.take().map(|j| &input[j + 1..i]);
                let raw = input[start..i].trim();
                start = i + 1;
                let clean = std::mem::take(&mut cmd);
                let key = clean
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_ascii_uppercase();
                let matrix_command = match block.as_str() {
                    "DATA" | "CHARACTERS" => matches!(
                        key.as_str(),
                        "DIMENSIONS" | "FORMAT" | "MATRIX" | "TAXLABELS"
                    ),
                    "TAXA" => matches!(key.as_str(), "DIMENSIONS" | "TAXLABELS"),
                    _ => false,
                };
                if key == "BEGIN"
                    || key == "END"
                    || key == "ENDBLOCK"
                    || matches!(block.as_str(), "SETS" | "ASSUMPTIONS" | "NOTES" | "SEAVIEW")
                        && matches!(key.as_str(), "TEXT" | "TAXSET" | "CHARSET")
                    || matrix_command
                {
                    for note in &comments {
                        m.extra.push((String::new(), note.to_string()))
                    }
                }
                comments.clear();
                if key == "BEGIN" {
                    block = clean
                        .split_whitespace()
                        .nth(1)
                        .unwrap_or("")
                        .to_ascii_uppercase();
                    translations.clear();
                    continue;
                }
                if key == "END" || key == "ENDBLOCK" {
                    if !other.is_empty() {
                        m.extra.push((block.clone(), std::mem::take(&mut other)))
                    }
                    block.clear();
                    continue;
                }
                if matrix_command {
                    continue;
                }
                let (w, quoted) = words(&clean);
                match (block.as_str(), key.as_str()) {
                    ("SETS" | "ASSUMPTIONS", "CHARSET" | "TAXSET") if w.len() > 2 => {
                        let site = key == "CHARSET";
                        // Quoted numeric taxon labels are names. Bare numbers and ranges are indices.
                        let mut members = Vec::new();
                        let complete = w[2..].iter().zip(&quoted[2..]).all(|(s, &literal)| {
                            if (site || !literal)
                                && let Ok(v) = positions(s, if site { width } else { a.rows.len() })
                            {
                                members.extend(v);
                                true
                            } else if !site
                                && let Some(i) = a.rows.iter().position(|r| r.name == *s)
                            {
                                members.push(i);
                                true
                            } else {
                                false
                            }
                        });
                        if complete {
                            members.sort_unstable();
                            members.dedup();
                            (if site { &mut m.sites } else { &mut m.groups })
                                .insert(w[1].clone(), members);
                            continue;
                        }
                    }
                    ("NOTES", "TEXT")
                        if w.len() == 5
                            && w[1].eq_ignore_ascii_case("TAXON")
                            && w[3].eq_ignore_ascii_case("TEXT") =>
                    {
                        let idx = (!quoted[2])
                            .then(|| w[2].parse::<usize>().ok())
                            .flatten()
                            .and_then(|n| n.checked_sub(1))
                            .filter(|&i| i < a.rows.len())
                            .or_else(|| a.rows.iter().position(|r| r.name == w[2]));
                        if let Some(r) = idx.and_then(|i| a.rows.get_mut(i)) {
                            if !r.note.is_empty() {
                                r.note.push('\n')
                            }
                            r.note.push_str(&w[4]);
                            continue;
                        }
                    }
                    ("SEAVIEW", "TEXT") if w.len() >= 4 => {
                        if w[1].eq_ignore_ascii_case("HEADER") {
                            m.header = w[3].clone();
                            continue;
                        }
                        if w[1].eq_ignore_ascii_case("FOOTER") && w.len() == 5 {
                            m.tracks
                                .insert(w[2].clone(), w[4].replace(['\r', '\n'], ""));
                            continue;
                        }
                    }
                    ("TREES", "TRANSLATE") => {
                        for pair in w[1..].as_chunks::<2>().0 {
                            translations.insert(pair[0].clone(), pair[1].clone());
                        }
                        continue;
                    }
                    ("TREES", "TREE" | "UTREE") if w.len() >= 2 => {
                        if let Some(body) = body {
                            let mut tree = format!("{};", body.trim());
                            if !translations.is_empty()
                                && let Ok(mut t) = crate::tree::parse(&tree)
                            {
                                t.rename_leaves(&translations);
                                tree = t.newick().trim().into()
                            }
                            m.trees.push((
                                w[if w[1] == "*" && w.len() > 2 { 2 } else { 1 }].clone(),
                                tree,
                            ));
                            continue;
                        }
                    }
                    _ => (),
                }
                writeln!(other, "{raw};").unwrap()
            }
            _ => cmd.push(c),
        }
    }
}
