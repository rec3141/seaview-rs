//! Consensus calls use observed columns only. An absent tail is distinct from an explicit gap.
use crate::{Alignment, Row, Site};
use serde::{Deserialize, Serialize};

/// IUPAC symbols indexed by a bit set of A, C, G and T, in that order.
pub const SYMBOLS: &[u8; 16] = b"-ACMGRSVTWYHKDBN";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Consensus {
    pub threshold: u8,
    pub count_gaps: bool,
    pub iupac: bool,
}

impl Default for Consensus {
    fn default() -> Self {
        Self {
            threshold: 60,
            count_gaps: false,
            iupac: false,
        }
    }
}

impl Consensus {
    fn call(self, counts: &[usize; 128], protein: bool, mut total: usize) -> u8 {
        let gaps = counts[b'-' as usize];
        if !self.count_gaps {
            total -= gaps;
        }
        if total == 0 {
            return b'-';
        }
        let unknown = if protein { b'X' } else { b'N' };
        if !protein && !self.iupac {
            total -= counts[b'N' as usize];
            if total == 0 {
                return b'N';
            }
        }
        let required = (total * self.threshold.clamp(1, 100) as usize).div_ceil(100);
        let choices: &[u8] = if protein {
            b"ACDEFGHIKLMNPQRSTVWY*"
        } else {
            b"ACGTU"
        };
        let mut peak = 0;
        let mut best = unknown;
        for &base in choices {
            let count = counts[base as usize];
            if count > peak {
                peak = count;
                best = base;
            } else if count == peak {
                best = unknown;
            }
        }
        let gap_call = |peak| {
            (self.count_gaps && gaps > 0 && gaps >= peak).then_some(
                if gaps > peak && gaps >= required {
                    b'-'
                } else {
                    unknown
                },
            )
        };
        if protein || !self.iupac {
            if let Some(call) = gap_call(peak) {
                return call;
            }
            return if peak >= required { best } else { unknown };
        }
        // Each IUPAC letter represents a four-bit set. Pool equally frequent
        // symbols before testing the threshold so input order cannot break ties.
        let mut ranked = [(0usize, 0usize); 15];
        let mut known = 0;
        for (mask, &letter) in SYMBOLS.iter().enumerate().skip(1) {
            let mut n = counts[letter as usize];
            if letter == b'T' {
                n += counts[b'U' as usize];
            }
            ranked[mask - 1] = (n, mask);
            known += n;
        }
        ranked[14].0 += total - known - if self.count_gaps { gaps } else { 0 };
        ranked.sort_unstable_by_key(|entry| std::cmp::Reverse(entry.0));
        if let Some(call) = gap_call(ranked[0].0) {
            return call;
        }
        let (mut sum, mut mask) = (0, 0);
        for (i, &(count, bits)) in ranked.iter().enumerate() {
            if count == 0 {
                break;
            }
            sum += count;
            mask |= bits;
            if sum >= required && ranked.get(i + 1).is_none_or(|x| x.0 < count) {
                return if mask == 8 && counts[b'U' as usize] > counts[b'T' as usize] {
                    b'U'
                } else {
                    SYMBOLS[mask]
                };
            }
        }
        unknown
    }
}

impl Alignment {
    pub fn sites_with(&self, settings: Consensus) -> Vec<Site> {
        self.summarize(&self.rows.iter().collect::<Vec<_>>(), settings)
    }

    pub fn consensus_row(&self, selection: &[usize], settings: Consensus) -> Row {
        let rows: Vec<_> = selection.iter().map(|&i| &self.rows[i]).collect();
        let mut row = Row::new(&self.unique_name(&format!("Consensus{}", settings.threshold)));
        row.seq = self
            .summarize(&rows, settings)
            .into_iter()
            .map(|s| s.consensus)
            .collect();
        row
    }

    pub fn unique_name(&self, base: &str) -> String {
        let mut name = base.to_owned();
        let mut n = 2;
        while self.rows.iter().any(|r| r.name == name) {
            name = format!("{base}_{n}");
            n += 1;
        }
        name
    }

    fn summarize(&self, rows: &[&Row], settings: Consensus) -> Vec<Site> {
        let width = rows.iter().map(|r| r.seq.len()).max().unwrap_or(0);
        (0..width)
            .map(|i| {
                let mut counts = [0usize; 128];
                let (mut observed, mut residues, mut peak, mut distinct) = (0, 0, 0, 0);
                for row in rows {
                    let Some(byte) = row.seq.get(i) else { continue };
                    let b = byte.to_ascii_uppercase();
                    observed += 1;
                    let count = &mut counts[b as usize];
                    *count += 1;
                    if b != b'-' {
                        residues += 1;
                        distinct += usize::from(*count == 1);
                        peak = peak.max(*count);
                    }
                }
                Site {
                    consensus: settings.call(&counts, self.protein, observed),
                    support: peak as f32 / rows.len() as f32,
                    variable: distinct > 1,
                    gaps: rows.len() - residues,
                }
            })
            .collect()
    }
}
