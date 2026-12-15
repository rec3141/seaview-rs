//! Run an installed aligner in a private workspace and restore identifiers by index.
use crate::{Alignment, Result, formats};
use std::fmt::Write;
use std::{fs, path::PathBuf, process::Command};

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
    fn binary(self) -> PathBuf {
        let name = self.name();
        for prefix in ["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin"] {
            let file = PathBuf::from(prefix).join(name);
            if file.is_file() {
                return file;
            }
        }
        name.into()
    }
}

pub fn run(mut a: Alignment, tool: Tool) -> Result<Alignment> {
    if a.rows.len() < 2 {
        return Err("Alignment requires at least two sequences".into());
    }
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut input = String::new();
    for (i, r) in a.rows.iter().enumerate() {
        let raw = r.text().replace('-', "");
        if raw.is_empty() {
            return Err(format!("{} contains only gaps", r.name));
        }
        writeln!(input, ">sv{i}\n{raw}").unwrap();
    }
    fs::write(dir.path().join("in.fa"), input).map_err(|e| e.to_string())?;
    let mut cmd = Command::new(tool.binary());
    cmd.current_dir(dir.path());
    match tool {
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
    let (aligned, _) = formats::parse(&result)?;
    let width = aligned.width();
    let mut seen = vec![false; a.rows.len()];
    for row in aligned.rows {
        let idx = row
            .name
            .strip_prefix("sv")
            .and_then(|s| s.parse::<usize>().ok())
            .filter(|i| *i < a.rows.len())
            .ok_or("Unexpected sequence ID")?;
        let original = &mut a.rows[idx];
        if seen[idx]
            || row.seq.len() != width
            || !row
                .text()
                .replace('-', "")
                .eq_ignore_ascii_case(&original.text().replace('-', ""))
        {
            return Err(
                "Rejected aligner output with changed residues, duplicate IDs or unequal lengths"
                    .into(),
            );
        }
        seen[idx] = true;
        let mut bases = original.seq.iter().copied().filter(|b| *b != b'-');
        original.seq = row
            .seq
            .into_iter()
            .map(|b| if b == b'-' { b } else { bases.next().unwrap() })
            .collect();
    }
    if seen.contains(&false) {
        return Err("Aligner dropped sequences".into());
    }
    Ok(a)
}
