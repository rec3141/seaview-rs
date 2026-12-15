//! Shared document model for the editor and command-line tools.
pub mod align;
pub mod analysis;
pub mod consensus;
pub mod formats;
pub mod helpers;
pub mod inference;
pub mod metadata;
mod tool_ids;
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
    pub fn gaps(&self, width: usize) -> usize {
        width.saturating_sub(self.seq.len()) + self.seq.iter().filter(|&&b| b == b'-').count()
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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Alignment {
    pub rows: Vec<Row>,
    pub protein: bool,
    pub meta: metadata::Metadata,
    #[doc(hidden)]
    pub source: metadata::Source,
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
            let mut bases = 0;
            let mut only_iupac = true;
            for b in rows
                .iter()
                .flat_map(|r| &r.seq)
                .filter(|b| b.is_ascii_alphabetic() || **b == b'*')
            {
                total += 1;
                let b = b.to_ascii_uppercase();
                let b = if b == b'U' { b'T' } else { b };
                match b {
                    b'A' => bases |= 1,
                    b'C' => bases |= 2,
                    b'G' => bases |= 4,
                    b'T' => bases |= 8,
                    b'N' => (),
                    _ => {
                        only_iupac &= consensus::SYMBOLS.contains(&b);
                        continue;
                    }
                }
                dna += 1;
            }
            // Ambiguity-rich nucleotide files can contain few unambiguous bases.
            dna * 100 < total * 80 && !(only_iupac && bases == 15)
        });
        Ok(Self {
            rows,
            protein,
            meta: Default::default(),
            source: Default::default(),
        })
    }
    pub fn width(&self) -> usize {
        self.rows.iter().map(|r| r.seq.len()).max().unwrap_or(0)
    }
    pub fn sites(&self) -> Vec<Site> {
        self.sites_with(consensus::Consensus::default())
    }
    pub fn insert_gap(&mut self, rows: &[usize], col: usize) {
        self.insert_gaps(rows, col, 1)
    }
    pub fn insert_gaps(&mut self, rows: &[usize], col: usize, count: usize) {
        if rows.len() == self.rows.len() && col <= self.width() {
            let mut map: Vec<_> = (0..self.width()).map(Some).collect();
            map.splice(col..col, std::iter::repeat_n(None, count));
            self.meta.columns(&map);
        }
        for &i in rows {
            let s = &mut self.rows[i].seq;
            if col > s.len() {
                s.resize(col, b'-')
            }
            s.splice(col..col, std::iter::repeat_n(b'-', count));
        }
    }
    pub fn backspace(&mut self, rows: &[usize], col: usize) -> Result<()> {
        self.remove_gaps(rows, col, 1)
    }
    pub fn remove_gaps(&mut self, rows: &[usize], col: usize, count: usize) -> Result<()> {
        let Some(start) = col.checked_sub(count) else {
            return Err("Not enough columns to the left".into());
        };
        if !rows.iter().all(|&i| {
            self.rows[i]
                .seq
                .get(start..col)
                .is_some_and(|s| s.iter().all(|&b| b == b'-'))
        }) {
            return Err(format!(
                "Need {count} gap(s) to the left in every target row"
            ));
        }
        if rows.len() == self.rows.len() {
            self.meta.columns(
                &(0..start)
                    .chain(col..self.width())
                    .map(Some)
                    .collect::<Vec<_>>(),
            );
        }
        for &i in rows {
            let s = &mut self.rows[i].seq;
            s.drain(start..col);
            if s.is_empty() {
                s.push(b'-')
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
        self.meta.columns(
            &(0..sites.len())
                .filter(|&j| sites[j].gaps < n)
                .map(Some)
                .collect::<Vec<_>>(),
        );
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
        let mut view = Self::from_rows(rows, Some(true))?;
        view.meta = self.meta.clone();
        view.meta.columns(
            &(0..view.width())
                .map(|i| Some(frame + i * 3))
                .collect::<Vec<_>>(),
        );
        Ok(view)
    }
}

pub fn codon(triplet: &[u8; 3]) -> u8 {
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
    write_bytes(path, text.as_bytes())
}
pub fn write_bytes(path: &Path, text: &[u8]) -> Result<()> {
    fn save(path: &Path, text: &[u8]) -> std::io::Result<()> {
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        if let Ok(meta) = std::fs::metadata(path) {
            tmp.as_file().set_permissions(meta.permissions())?;
        }
        tmp.write_all(text)?;
        tmp.as_file().sync_all()?;
        tmp.persist(path)?;
        Ok(())
    }
    save(path, text).map_err(|e| format!("{} — {e}", path.display()))
}

impl Alignment {
    pub fn select_data(&self, rows: &[usize], cols: &[usize]) -> Self {
        let mut a = self.clone();
        a.rows = rows
            .iter()
            .map(|&i| {
                let mut r = self.rows[i].clone();
                if !cols.is_empty() {
                    r.seq = cols
                        .iter()
                        .map(|&j| r.seq.get(j).copied().unwrap_or(b'-'))
                        .collect()
                }
                r
            })
            .collect();
        metadata::remap(
            &mut a.meta.groups,
            &rows.iter().copied().map(Some).collect::<Vec<_>>(),
        );
        if !cols.is_empty() {
            a.meta
                .columns(&cols.iter().copied().map(Some).collect::<Vec<_>>())
        }
        if rows.len() != self.rows.len() {
            a.meta.trees.clear()
        }
        a
    }
}
