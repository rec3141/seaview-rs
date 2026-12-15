//! Run an installed aligner in a private workspace and restore identifiers by index.
use crate::{Alignment, Result, formats, tool_ids::ToolIds};
use std::fmt::Write;
use std::fs;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Tool {
    Clustal,
    Muscle,
    Mafft,
}
impl Tool {
    pub const ALL: [Self; 3] = [Self::Clustal, Self::Muscle, Self::Mafft];
    pub fn label(self) -> &'static str {
        match self {
            Self::Clustal => "Clustal Omega",
            Self::Muscle => "MUSCLE 5",
            Self::Mafft => "MAFFT",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Clustal => "clustalo",
            Self::Muscle => "muscle",
            Self::Mafft => "mafft",
        }
    }
}

pub fn run(a: Alignment, tool: Tool) -> Result<Alignment> {
    region(a, tool, &[], &[], false)
}
pub fn region(
    mut a: Alignment,
    tool: Tool,
    rows: &[usize],
    sites: &[usize],
    profile: bool,
) -> Result<Alignment> {
    let width = a.width();
    let targets: Vec<_> = if rows.is_empty() || profile {
        (0..a.rows.len()).collect()
    } else {
        rows.to_vec()
    };
    if targets.len() < 2 {
        return Err("Select at least two rows".into());
    }
    if profile && (rows.is_empty() || rows.len() == a.rows.len() || tool != Tool::Clustal) {
        return Err("Select the first profile and leave the second unselected. Profile alignment uses Clustal Omega.".into());
    }
    if rows.iter().collect::<std::collections::HashSet<_>>().len() != rows.len()
        || sites.iter().any(|&j| j >= width)
        || sites.windows(2).any(|w| w[0] >= w[1])
        || rows.iter().any(|&i| i >= a.rows.len())
    {
        return Err("Invalid selection".into());
    }
    let runs = if sites.is_empty() {
        vec![(0, width - 1)]
    } else {
        crate::metadata::intervals(sites)
    };
    for (start, end) in runs.into_iter().rev() {
        let cols: Vec<_> = (start..=end).collect();
        let selected = a.select_data(&targets, &cols);
        let result = execute(selected, tool, if profile { rows } else { &[] })?;
        let span = cols.len();
        let len = if targets.len() == a.rows.len() {
            result.width()
        } else {
            span.max(result.width())
        };
        let mut mapping: Vec<_> = (0..a.width()).map(Some).collect();
        mapping.splice(
            start..=end,
            (0..len).map(|i| (i < span).then_some(start + i)),
        );
        a.meta.columns(&mapping);
        for (i, row) in a.rows.iter_mut().enumerate() {
            if len == span && !targets.contains(&i) {
                continue;
            }
            if row.seq.len() <= end {
                row.seq.resize(end + 1, b'-')
            }
            if let Some(k) = targets.iter().position(|&x| x == i) {
                let mut seq = result.rows[k].seq.clone();
                seq.resize(len, b'-');
                row.seq.splice(start..=end, seq);
            } else {
                row.seq
                    .splice(end + 1..end + 1, std::iter::repeat_n(b'-', len - span));
            }
        }
    }
    Ok(a)
}

fn execute(a: Alignment, tool: Tool, profile: &[usize]) -> Result<Alignment> {
    if a.rows.len() < 2 {
        return Err("Alignment requires at least two sequences".into());
    }
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut input = String::new();
    let mut second = String::new();
    let mut ids = ToolIds::default();
    for (i, r) in a.rows.iter().enumerate() {
        let raw = r.text().replace('-', "");
        if raw.is_empty() {
            return Err(format!("{} contains only gaps", r.name));
        }
        let target = if profile.is_empty() || profile.contains(&i) {
            &mut input
        } else {
            &mut second
        };
        writeln!(
            target,
            ">{}\n{}",
            ids.issue(i)?,
            if profile.is_empty() { &raw } else { r.text() }
        )
        .unwrap();
    }
    fs::write(dir.path().join("in.fa"), input).map_err(|e| e.to_string())?;
    let mut cmd = crate::helpers::Helper::Aligner(tool).command()?;
    cmd.current_dir(dir.path());
    match tool {
        Tool::Clustal if !profile.is_empty() => {
            fs::write(dir.path().join("second.fa"), second).map_err(|e| e.to_string())?;
            cmd.args([
                "--p1=in.fa",
                "--p2=second.fa",
                "-o",
                "out.fa",
                "--outfmt=fasta",
            ])
        }
        Tool::Clustal => cmd.args(["-i", "in.fa", "-o", "out.fa", "--outfmt=fasta"]),
        Tool::Muscle => cmd.args(["-align", "in.fa", "-output", "out.fa"]),
        Tool::Mafft => cmd.args(["--auto", "in.fa"]),
    };
    let output = cmd.output().map_err(|e| {
        format!(
            "Could not start {}. Check its installation. {e}",
            tool.name()
        )
    })?;
    if !output.status.success() {
        return Err(format!(
            "{} failed. {}",
            tool.name(),
            String::from_utf8_lossy(&output.stderr)
                .chars()
                .take(340)
                .collect::<String>()
        ));
    }
    let result = if matches!(tool, Tool::Mafft) {
        String::from_utf8(output.stdout).map_err(|e| e.to_string())?
    } else {
        fs::read_to_string(dir.path().join("out.fa")).map_err(|e| e.to_string())?
    };
    restore_rows(a, ids, &result)
}

fn restore_rows(mut a: Alignment, mut ids: ToolIds, result: &str) -> Result<Alignment> {
    let (aligned, _) = formats::parse(result)?;
    let width = aligned.width();
    for row in aligned.rows {
        let idx = ids.take(&row.name)?;
        let original = &mut a.rows[idx];
        if row.seq.len() != width
            || !row
                .text()
                .replace('-', "")
                .eq_ignore_ascii_case(&original.text().replace('-', ""))
        {
            return Err("Rejected aligner output with changed residues or unequal lengths".into());
        }
        let mut bases = original.seq.iter().copied().filter(|b| *b != b'-');
        original.seq = row
            .seq
            .into_iter()
            .map(|b| if b == b'-' { b } else { bases.next().unwrap() })
            .collect();
    }
    ids.finish()?;
    Ok(a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reordered_helper_results_restore_original_rows_and_reject_bad_ids() {
        let a = formats::parse(">SV00000001 first\naCgT\n>second\nacgt")
            .unwrap()
            .0;
        let restore = |output: &str| {
            let mut ids = ToolIds::default();
            for i in 0..a.rows.len() {
                ids.issue(i).unwrap();
            }
            restore_rows(a.clone(), ids, output)
        };
        let result = restore(">SV00000001\nA-CGT\n>SV00000000\nACG-T").unwrap();
        assert_eq!(result.rows[0].text(), "aCg-T");
        assert_eq!(result.rows[0].name, "SV00000001");
        assert_eq!(result.rows[0].note, "first");
        assert_eq!(result.rows[1].text(), "a-cgt");
        for bad in [
            "SV0000000",
            "SV00000001",
            "SV0000000X",
            "SV00000002",
            "SV+0000000",
        ] {
            assert!(restore(&format!(">SV00000001\nACGT\n>{bad}\nACGT")).is_err());
        }
        assert!(restore(">SV00000001\nACGT").is_err());
    }
}
