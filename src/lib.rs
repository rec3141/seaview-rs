//! Shared document model for the editor and command-line tools.
pub mod align;
pub mod formats;
pub mod tree;

use std::io::Write;
use std::path::Path;

pub type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub name: String,
    pub note: String,
    pub seq: Vec<u8>,
}
impl Row {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.trim().into(),
            note: String::new(),
            seq: vec![],
        }
    }
    pub fn at(&self, col: usize) -> u8 {
        self.seq
            .get(col)
            .copied()
            .unwrap_or(b'-')
            .to_ascii_uppercase()
    }
    pub fn push(&mut self, line: &str) -> Result<()> {
        for b in line.bytes() {
            match b {
                b'a'..=b'z' | b'A'..=b'Z' | b'-' | b'*' | b'?' => self.seq.push(b),
                b'.' | b'~' => self.seq.push(b'-'),
                b'0'..=b'9' => (),
                _ if b.is_ascii_whitespace() => (),
                _ => return Err(format!("Invalid sequence character in {}", self.name)),
            }
        }
        Ok(())
    }
    pub fn text(&self) -> &str {
        std::str::from_utf8(&self.seq).unwrap()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alignment {
    pub rows: Vec<Row>,
    pub protein: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub consensus: u8,
    pub support: f32,
    pub variable: bool,
    pub gaps: usize,
}

impl Alignment {
    pub fn from_rows(rows: Vec<Row>, protein: Option<bool>) -> Result<Self> {
        if rows.is_empty() || rows.iter().any(|r| r.name.is_empty() || r.seq.is_empty()) {
            return Err("Each sequence needs a name and at least one residue or gap".into());
        }
        let protein = protein.unwrap_or_else(|| {
            let mut total = 0usize;
            let mut dna = 0;
            for b in rows
                .iter()
                .flat_map(|r| &r.seq)
                .filter(|b| b.is_ascii_alphabetic() || **b == b'*')
            {
                total += 1;
                dna += usize::from(b"ACGTUN".contains(&b.to_ascii_uppercase()));
            }
            dna * 100 < total * 80
        });
        Ok(Self { rows, protein })
    }
    pub fn width(&self) -> usize {
        self.rows.iter().map(|r| r.seq.len()).max().unwrap_or(0)
    }
    pub fn sites(&self) -> Vec<Site> {
        (0..self.width())
            .map(|i| {
                let mut counts = [0usize; 128];
                let (mut best, mut peak, mut gaps, mut distinct) = (b'-', 0, 0, 0);
                for row in &self.rows {
                    let b = row.at(i);
                    if b == b'-' {
                        gaps += 1;
                        continue;
                    }
                    let n = &mut counts[b as usize];
                    *n += 1;
                    if *n == 1 {
                        distinct += 1;
                    }
                    if *n > peak {
                        best = b;
                        peak = *n;
                    }
                }
                Site {
                    consensus: best,
                    support: peak as f32 / self.rows.len() as f32,
                    variable: distinct > 1,
                    gaps,
                }
            })
            .collect()
    }
    pub fn insert_gap(&mut self, rows: &[usize], col: usize) {
        for &i in rows {
            let s = &mut self.rows[i].seq;
            if col > s.len() {
                s.resize(col, b'-');
            }
            s.insert(col, b'-');
        }
    }
    pub fn backspace(&mut self, rows: &[usize], col: usize) -> Result<()> {
        if col == 0
            || !rows
                .iter()
                .all(|&i| self.rows[i].seq.get(col - 1) == Some(&b'-'))
        {
            return Err("Backspace needs a gap to the left in every selected row".into());
        }
        for &i in rows {
            let s = &mut self.rows[i].seq;
            s.remove(col - 1);
            if s.is_empty() {
                s.push(b'-');
            }
        }
        Ok(())
    }
    pub fn strip_empty(&mut self) -> Result<()> {
        let sites = self.sites();
        let n = self.rows.len();
        if sites.iter().all(|s| s.gaps == n) {
            return Err("All columns contain only gaps".into());
        }
        for r in &mut self.rows {
            r.seq = (0..r.seq.len())
                .filter(|&i| sites[i].gaps < n)
                .map(|i| r.seq[i])
                .collect();
            if r.seq.is_empty() {
                r.seq.push(b'-');
            }
        }
        Ok(())
    }
    pub fn translated(&self, frame: usize) -> Result<Self> {
        if self.protein || frame > 2 {
            return Err("Select a nucleotide alignment and frame 1–3".into());
        }
        let mut rows = self.rows.clone();
        for row in &mut rows {
            row.seq = row
                .seq
                .get(frame..)
                .unwrap_or_default()
                .as_chunks::<3>()
                .0
                .iter()
                .map(codon)
                .collect();
            if row.seq.is_empty() {
                return Err(format!("No complete codon in {}", row.name));
            }
        }
        Self::from_rows(rows, Some(true))
    }
}

fn codon(triplet: &[u8; 3]) -> u8 {
    const TABLE: &[u8] = b"FFLLSSSSYY**CC*WLLLLPPPPHHQQRRRRIIIMTTTTNNKKSSRRVVVVAAAADDEEGGGG";
    if triplet == b"---" {
        return b'-';
    }
    let mut code = 0;
    for base in triplet {
        code = 4 * code
            + match base.to_ascii_uppercase() {
                b'T' | b'U' => 0,
                b'C' => 1,
                b'A' => 2,
                b'G' => 3,
                _ => return b'X',
            };
    }
    TABLE[code]
}

pub fn write_file(path: &Path, text: &str) -> Result<()> {
    fn save(path: &Path, text: &str) -> std::io::Result<()> {
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        if let Ok(meta) = std::fs::metadata(path) {
            tmp.as_file().set_permissions(meta.permissions())?;
        }
        tmp.write_all(text.as_bytes())?;
        tmp.as_file().sync_all()?;
        tmp.persist(path)?;
        Ok(())
    }
    save(path, text).map_err(|e| format!("{} — {e}", path.display()))
}
