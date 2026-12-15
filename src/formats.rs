use crate::{Alignment, Result, Row};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Format {
    Fasta,
    Nexus,
    Clustal,
    Phylip,
    Mase,
    Msf,
}
impl Format {
    pub const ALL: [Self; 6] = [
        Self::Fasta,
        Self::Nexus,
        Self::Clustal,
        Self::Phylip,
        Self::Mase,
        Self::Msf,
    ];
    pub fn loses_annotations(self, a: &Alignment, full_header: bool) -> bool {
        match self {
            Self::Nexus => false,
            Self::Mase => !a.meta.extra.is_empty(),
            Self::Fasta => {
                a.meta != Default::default()
                    || a.rows.iter().any(|r| {
                        r.note.contains(['\n', '\r']) || (full_header && !r.note.is_empty())
                    })
            }
            _ => a.meta != Default::default() || a.rows.iter().any(|r| !r.note.is_empty()),
        }
    }

    pub fn ext(self) -> &'static str {
        match self {
            Self::Fasta => "fasta",
            Self::Nexus => "nxs",
            Self::Clustal => "aln",
            Self::Phylip => "phy",
            Self::Mase => "mase",
            Self::Msf => "msf",
        }
    }
    pub fn by_ext(ext: &str) -> Result<Self> {
        match ext.to_lowercase().as_str() {
            "fa" | "fna" | "faa" | "fas" | "fasta" => Ok(Self::Fasta),
            "nxs" | "nex" | "nexus" => Ok(Self::Nexus),
            "aln" | "clustal" | "clu" => Ok(Self::Clustal),
            "phy" | "phylip" => Ok(Self::Phylip),
            "mase" | "mse" => Ok(Self::Mase),
            "msf" => Ok(Self::Msf),
            _ => Err("Choose a FASTA, NXS, ALN, PHY, MASE or MSF extension".into()),
        }
    }
}
pub fn parse(input: &str) -> Result<(Alignment, Format)> {
    parse_with_headers(input, false)
}
pub fn parse_with_headers(input: &str, full_header: bool) -> Result<(Alignment, Format)> {
    let raw = input;
    let mut gap = '-';
    let input = input.trim_start_matches('\u{feff}').trim();
    let first = input.lines().next().unwrap_or("").to_ascii_uppercase();
    let (rows, kind, fmt) = if first.starts_with('>') {
        let mut rows = vec![];
        for line in input.lines().map(str::trim) {
            if let Some(header) = line.strip_prefix('>') {
                let (name, note) = if full_header {
                    (header.trim(), "")
                } else {
                    header
                        .trim()
                        .split_once(char::is_whitespace)
                        .unwrap_or((header.trim(), ""))
                };
                let mut row = Row::new(name);
                row.note = note.trim().into();
                rows.push(row);
            } else if !line.starts_with(';') {
                rows.last_mut().unwrap().push(line)?;
            }
        }
        (rows, None, Format::Fasta)
    } else if first.starts_with("#NEXUS") {
        let (rows, kind, symbol) = nexus(input)?;
        gap = symbol;
        (rows, kind, Format::Nexus)
    } else if first.starts_with(';') {
        let mut rows: Vec<Row> = vec![];
        let mut comments = vec![];
        for line in input
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.starts_with(";;"))
        {
            if let Some(c) = line.strip_prefix(';') {
                comments.push(c.trim());
            } else if !comments.is_empty() {
                let mut r = Row::new(line);
                r.note = comments.join("\n");
                comments.clear();
                rows.push(r);
            } else {
                rows.last_mut().ok_or("Missing MASE comment")?.push(line)?;
            }
        }
        (rows, None, Format::Mase)
    } else if first.starts_with("CLUSTAL") || first.starts_with("MUSCLE") {
        (blocks(input.lines().skip(1))?, None, Format::Clustal)
    } else if let Some((header, body)) = input.split_once("//").filter(|(h, _)| h.contains("MSF:"))
    {
        (
            blocks(body.lines())?,
            Some(header.contains("Type: P")),
            Format::Msf,
        )
    } else {
        let mut lines = input.lines();
        let dims: Vec<_> = lines
            .next()
            .unwrap_or_default()
            .split_whitespace()
            .collect();
        let dim = |i: usize| {
            dims.get(i)
                .and_then(|x| x.parse::<usize>().ok())
                .filter(|n| *n > 0)
                .ok_or("Unrecognized alignment format")
        };
        let (n, w) = (dim(0)?, dim(1)?);
        let lines: Vec<_> = lines.filter(|s| !s.trim().is_empty()).collect();
        let mut found = None;
        for fixed in [false, true] {
            for interleave in [false, true] {
                if let Ok(rows) = matrix(&lines, n, w, interleave, fixed) {
                    found = Some(rows);
                    break;
                }
            }
            if found.is_some() {
                break;
            }
        }
        (
            found.ok_or("PHYLIP dimensions do not match the matrix")?,
            None,
            Format::Phylip,
        )
    };
    let mut a = Alignment::from_rows(rows, kind)?;
    if matches!(fmt, Format::Nexus | Format::Mase) {
        if fmt == Format::Nexus {
            crate::metadata::read_nexus(input, &mut a)
        } else {
            crate::metadata::read_mase(input, &mut a)?
        }
        a.source.0 = Some((fmt, raw.into(), gap));
    }
    Ok((a, fmt))
}

fn blocks<'a>(lines: impl Iterator<Item = &'a str>) -> Result<Vec<Row>> {
    let mut rows: Vec<Row> = vec![];
    for line in lines {
        let mut words = line.split_whitespace();
        let Some(name) = words.next() else { continue };
        if line
            .bytes()
            .all(|c| c.is_ascii_whitespace() || c.is_ascii_digit() || b"*:.".contains(&c))
            && (name.bytes().all(|c| b"*:.".contains(&c))
                || words.clone().all(|w| w.bytes().all(|b| b.is_ascii_digit())))
        {
            continue;
        }
        let idx = rows.iter().position(|r| r.name == name).unwrap_or_else(|| {
            rows.push(Row::new(name));
            rows.len() - 1
        });
        for word in words {
            rows[idx].push(word)?;
        }
    }
    if rows.iter().any(|r| r.seq.len() != rows[0].seq.len()) {
        return Err("Incomplete alignment block".into());
    }
    Ok(rows)
}

fn named(line: &str, fixed: bool) -> Result<(String, &str)> {
    if fixed {
        let (a, b) = line.split_at_checked(10).ok_or("Short PHYLIP line")?;
        return Ok((a.trim().into(), b));
    }
    let line = line.trim();
    if let Some(mut s) = line.strip_prefix('\'') {
        let mut name = String::new();
        loop {
            let (chunk, tail) = s.split_once('\'').ok_or("Unclosed quoted name")?;
            name.push_str(chunk);
            if let Some(rest) = tail.strip_prefix('\'') {
                name.push('\'');
                s = rest;
            } else {
                return Ok((name, tail.trim()));
            }
        }
    }
    let (a, b) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    Ok((a.into(), b.trim()))
}

fn matrix(lines: &[&str], n: usize, w: usize, interleave: bool, fixed: bool) -> Result<Vec<Row>> {
    let mut rows: Vec<Row> = vec![];
    let mut index = 0;
    for line in lines {
        if rows.len() < n && (interleave || rows.last().is_none_or(|r| r.seq.len() == w)) {
            let (name, s) = named(line, fixed)?;
            let mut r = Row::new(&name);
            r.push(s)?;
            rows.push(r);
        } else if interleave {
            let (name, s) = named(line, false)?;
            let r = &mut rows[index];
            r.push(if name == r.name && !s.is_empty() {
                s
            } else {
                line
            })?;
            index = (index + 1) % n;
        } else {
            rows.last_mut().ok_or("Missing name")?.push(line)?;
        }
    }
    if rows.len() != n || rows.iter().any(|r| r.seq.len() != w) {
        return Err("Matrix does not match declared dimensions".into());
    }
    Ok(rows)
}

fn nexus_interleaved(lines: &[&str], n: usize, width: usize) -> Result<Vec<Row>> {
    let mut rows = Vec::with_capacity(n);
    let mut labels = HashMap::new();
    for (i, line) in lines[..n].iter().enumerate() {
        let (name, seq) = named(line, false)?;
        let mut row = Row::new(&name);
        row.push(seq)?;
        if labels.insert(name, i).is_some() {
            return Err("Interleaved NEXUS requires unique taxon labels".into());
        }
        rows.push(row);
    }
    for block in lines[n..].chunks(n) {
        let mut seen = HashSet::new();
        for (position, line) in block.iter().enumerate() {
            let (name, seq) = named(line, false)?;
            let (i, part) = match labels.get(&name) {
                Some(&i) if !seq.is_empty() => (i, seq),
                _ => (position, *line),
            };
            if !seen.insert(i) {
                return Err("Repeated taxon in NEXUS interleave block".into());
            }
            rows[i].push(part)?;
        }
    }
    if rows.iter().any(|r| r.seq.len() != width) {
        return Err("Matrix does not match declared dimensions".into());
    }
    Ok(rows)
}

fn nexus(input: &str) -> Result<(Vec<Row>, Option<bool>, char)> {
    let mut clean = String::new();
    let mut quoted = false;
    let mut depth = 0usize;
    for ch in input.chars() {
        match ch {
            '[' if !quoted => depth += 1,
            ']' if depth > 0 => depth -= 1,
            _ if depth > 0 => continue,
            '\'' => {
                quoted = !quoted;
                clean.push(ch);
            }
            ';' if !quoted => clean.push('\0'),
            _ => clean.push(ch),
        }
    }
    if depth != 0 || quoted {
        return Err("Unclosed NEXUS comment or quote".into());
    }
    let mut n = 0;
    let mut w = 0;
    let mut interleave = false;
    let mut gap = '-';
    let mut kind = None;
    let mut rows = vec![];
    let mut block = String::new();
    for cmd in clean[6..].split('\0').map(str::trim) {
        let upper = cmd.to_ascii_uppercase();
        let tokens: Vec<_> = upper
            .split(|c: char| c.is_whitespace() || c == '=')
            .filter(|s| !s.is_empty())
            .collect();
        let value = |k: &str| tokens.windows(2).find(|a| a[0] == k).map(|a| a[1]);
        match tokens.first().copied() {
            Some("BEGIN") => block = tokens.get(1).unwrap_or(&"").to_string(),
            Some("END" | "ENDBLOCK") => block.clear(),
            _ if !matches!(block.as_str(), "DATA" | "CHARACTERS" | "TAXA") => continue,
            Some("DIMENSIONS") => {
                if let Some(v) = value("NTAX") {
                    n = v.parse().map_err(|_| "Invalid NTAX")?;
                }
                if let Some(v) = value("NCHAR") {
                    w = v.parse().map_err(|_| "Invalid NCHAR")?;
                }
            }
            Some("FORMAT") => {
                kind = match value("DATATYPE") {
                    Some("PROTEIN") => Some(true),
                    Some("DNA" | "RNA" | "NUCLEOTIDE") => Some(false),
                    None => None,
                    _ => return Err("Unsupported NEXUS datatype".into()),
                };
                interleave = tokens.contains(&"INTERLEAVE") && value("INTERLEAVE") != Some("NO");
                gap = value("GAP").and_then(|v| v.chars().next()).unwrap_or('-');
                let missing = value("MISSING")
                    .and_then(|v| v.chars().next())
                    .unwrap_or('?');
                if !matches!(gap, '-' | '.' | '~') || missing != '?' {
                    return Err("Unsupported NEXUS gap or missing-data symbol".into());
                }
                if tokens
                    .iter()
                    .any(|v| matches!(*v, "MATCHCHAR" | "TRANSPOSE" | "NOLABELS"))
                {
                    return Err("Unsupported NEXUS matrix option".into());
                }
            }
            Some("MATRIX") => {
                if n == 0 || w == 0 || !rows.is_empty() {
                    return Err("Expected a single matrix with NTAX and NCHAR".into());
                }
                let lines: Vec<_> = cmd[6..]
                    .lines()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .collect();
                rows = if interleave && lines.len() > n {
                    nexus_interleaved(&lines, n, w)?
                } else {
                    matrix(&lines, n, w, interleave, false)?
                };
            }
            _ => (),
        }
    }
    Ok((rows, kind, gap))
}

// Keep commands, translations and vendor blocks in their original positions for residue-only edits.
fn replace_matrix(raw: &str, a: &Alignment, gap: char) -> Option<String> {
    let mut quote = false;
    let mut depth = 0;
    let mut token = None;
    let mut matrix = None;
    let mut notes = String::new();
    let mut comment = 0;
    for (i, c) in raw.char_indices() {
        match c {
            '[' if !quote => {
                if depth == 0 {
                    comment = i
                }
                depth += 1
            }
            ']' if depth > 0 => {
                depth -= 1;
                if depth == 0 && matrix.is_some() {
                    notes.push_str(&raw[comment..=i]);
                    notes.push('\n')
                }
            }
            _ if depth > 0 => continue,
            '\'' => quote = !quote,
            ';' if !quote => {
                if let Some(start) = matrix {
                    let mut out = raw[..start].to_string();
                    out.push_str("MATRIX\n");
                    out.push_str(&notes);
                    let width = a.width();
                    for row in &a.rows {
                        write!(out, "  '{}' ", row.name.replace('\'', "''")).unwrap();
                        out.extend(row.text().chars().map(|c| if c == '-' { gap } else { c }));
                        out.extend(std::iter::repeat_n(gap, width - row.seq.len()));
                        out.push('\n');
                    }
                    out.push_str(&raw[i..]);
                    return Some(out);
                }
                token = None;
            }
            _ if !quote && token.is_none() && !c.is_whitespace() => {
                token = Some(i);
                if raw[i..]
                    .get(..6)
                    .is_some_and(|s| s.eq_ignore_ascii_case("MATRIX"))
                    && raw[i + 6..].starts_with(char::is_whitespace)
                {
                    matrix = Some(i)
                }
            }
            _ => (),
        }
    }
    None
}

fn checksum(seq: &str) -> usize {
    seq.bytes()
        .enumerate()
        .map(|(i, b)| (i % 57 + 1) * b.to_ascii_uppercase() as usize)
        .sum::<usize>()
        % 10000
}

pub fn encode(a: &Alignment, fmt: Format) -> Result<String> {
    encode_with_headers(a, fmt, false)
}
pub fn encode_with_headers(a: &Alignment, fmt: Format, full_header: bool) -> Result<String> {
    use Format::*;
    if let Some((f, raw, gap)) = &a.source.0
        && *f == fmt
        && let Ok((original, _)) = parse(raw)
    {
        if original == *a {
            return Ok(raw.to_string());
        }
        if fmt == Nexus
            && a.meta == original.meta
            && a.protein == original.protein
            && a.width() == original.width()
            && a.rows.len() == original.rows.len()
            && a.rows
                .iter()
                .zip(&original.rows)
                .all(|(x, y)| x.name == y.name && x.note == y.note)
            && let Some(updated) = replace_matrix(raw, a, *gap)
            && parse(&updated).is_ok_and(|(check, _)| check == *a)
        {
            return Ok(updated);
        }
    }
    let w = a.width();
    let n = a.rows.len();
    let mut out = String::new();
    let mut names = HashSet::new();
    let pad = |r: &Row| format!("{:-<width$}", r.text(), width = w);
    let quote = |s: &str| s.replace('\'', "''");
    let longest = a.rows.iter().map(|r| r.name.len()).max().unwrap_or(0) + 2;
    if (matches!(fmt, Clustal | Phylip | Msf) || (fmt == Fasta && !full_header))
        && a.rows.iter().any(|r| r.name.contains(char::is_whitespace))
    {
        return Err("Names with spaces require NEXUS or MASE".into());
    }
    if a.rows.iter().any(|r| !names.insert(&r.name)) {
        return Err("Give each sequence a unique name before export".into());
    }
    match fmt {
        Mase => out.push_str(&a.meta.mase()),
        Nexus => {
            let datatype = if a.protein { "PROTEIN" } else { "DNA" };
            out.push_str("#NEXUS\n");
            for (block, raw) in &a.meta.extra {
                if block.is_empty() {
                    writeln!(out, "{raw}").unwrap()
                }
            }
            writeln!(out, "BEGIN DATA;\n  DIMENSIONS NTAX={n} NCHAR={w};").unwrap();
            writeln!(out, "  FORMAT DATATYPE={datatype} GAP=- MISSING=?;\nMATRIX").unwrap();
        }
        Phylip => writeln!(out, "{n} {w}").unwrap(),
        Clustal => writeln!(out, "CLUSTAL multiple sequence alignment\n").unwrap(),
        Msf => {
            let checks: Vec<_> = a
                .rows
                .iter()
                .map(|r| checksum(&pad(r).replace('-', ".")))
                .collect();
            let (kind, code) = if a.protein { ("AA", "P") } else { ("NA", "N") };
            let sum = checks.iter().sum::<usize>() % 10000;
            writeln!(
                out,
                "!!{kind}_MULTIPLE_ALIGNMENT 1.0\n\n MSF: {w} Type: {code} Check: {sum} ..\n"
            )
            .unwrap();
            for (r, c) in a.rows.iter().zip(checks) {
                writeln!(out, " Name: {} Len: {w} Check: {c} Weight: 1.00", r.name).unwrap();
            }
            writeln!(out, "\n//\n").unwrap();
        }
        _ => (),
    }
    if matches!(fmt, Clustal | Msf) {
        for start in (0..w).step_by(60) {
            for r in &a.rows {
                write!(out, "{:<longest$}", r.name).unwrap();
                for i in start..(start + 60).min(w) {
                    let b = r.seq.get(i).copied().unwrap_or(b'-');
                    out.push(if fmt == Msf && b == b'-' {
                        '.'
                    } else {
                        b as char
                    });
                }
                out.push('\n');
            }
            out.push('\n');
        }
        return Ok(out);
    }
    for r in &a.rows {
        let note = r.note.replace(['\n', '\r'], " ");
        match fmt {
            Fasta => writeln!(
                out,
                ">{}{}{note}",
                r.name,
                if note.is_empty() { "" } else { " " }
            )
            .unwrap(),
            Mase => writeln!(out, "; {}\n{}", r.note.replace('\n', "\n; "), r.name).unwrap(),
            Nexus => {
                writeln!(out, "  '{}' {}", quote(&r.name), pad(r)).unwrap();
                continue;
            }
            Phylip => {
                writeln!(out, "{:<longest$}{}", r.name, pad(r)).unwrap();
                continue;
            }
            _ => unreachable!(),
        }
        for chunk in r.seq.chunks(80) {
            writeln!(out, "{}", std::str::from_utf8(chunk).unwrap()).unwrap();
        }
    }
    if fmt == Nexus {
        out.push_str(";\n");
        for (block, cmd) in &a.meta.extra {
            if matches!(block.as_str(), "DATA" | "CHARACTERS") {
                out.push_str(cmd)
            }
        }
        out.push_str("END;\nBEGIN NOTES;\n");
        for (i, r) in a
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.note.is_empty())
        {
            writeln!(out, "  TEXT TAXON={} TEXT='{}';", i + 1, quote(&r.note)).unwrap();
        }
        out.push_str("END;\n");
        out.push_str(&a.meta.nexus());
    }
    Ok(out)
}

pub enum Document {
    Alignment(Alignment, Format),
    Tree(crate::tree::Node),
}

/// Detect compression and document type from the stream, including extensionless files.
pub fn open(path: &std::path::Path) -> Result<Document> {
    open_with_headers(path, false)
}
pub fn open_with_headers(path: &std::path::Path, full_header: bool) -> Result<Document> {
    use std::io::{BufRead, BufReader, Read};
    let mut reader =
        BufReader::new(std::fs::File::open(path).map_err(|e| format!("{} — {e}", path.display()))?);
    let mut text = String::new();
    if reader
        .fill_buf()
        .map_err(|e| e.to_string())?
        .starts_with(&[0x1f, 0x8b])
    {
        flate2::read::MultiGzDecoder::new(reader).read_to_string(&mut text)
    } else {
        reader.read_to_string(&mut text)
    }
    .map_err(|e| format!("Could not read {} — {e}", path.display()))?;
    if text.contains('\r') {
        text = text.replace("\r\n", "\n").replace('\r', "\n");
    }
    let s = text.trim_start_matches('\u{feff}').trim_start();
    if s.starts_with(['(', '[']) {
        return crate::tree::parse(s).map(Document::Tree);
    }
    let (a, f) = parse_with_headers(s, full_header)?;
    Ok(Document::Alignment(a, f))
}
