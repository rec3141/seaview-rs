//! Private, per-user tool environments shared by the GUI and CLI.
use crate::{Result, align::Tool};
use sha2::{Digest, Sha256};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Helper {
    Aligner(Tool),
    Phyml,
}

struct Platform {
    name: &'static str,
    digest: &'static str,
    packages: [&'static str; 4],
}

macro_rules! platform {
    ($name:literal, $sha:literal) => {
        Platform {
            name: $name,
            digest: $sha,
            packages: [
                include_str!(concat!("../assets/helpers/", $name, "/clustalo.txt")),
                include_str!(concat!("../assets/helpers/", $name, "/muscle.txt")),
                include_str!(concat!("../assets/helpers/", $name, "/mafft.txt")),
                include_str!(concat!("../assets/helpers/", $name, "/phyml.txt")),
            ],
        }
    };
}
const PLATFORMS: [Platform; 3] = [
    platform!(
        "osx-arm64",
        "c547639f5caf742236641c362746abb4a3505774753ecd08fe341643670c4c01"
    ),
    platform!(
        "osx-64",
        "8421462a1ef1df9f7acd114f9e2a24c1332ce4f4e29f44465b4acb44e2755172"
    ),
    platform!(
        "linux-64",
        "701f39c06f8e6a670a0e186c8479b9e5c0502a2f0cda6cef65d83bdd2875e8bd"
    ),
];

fn platform() -> Result<&'static Platform> {
    match (env::consts::OS, env::consts::ARCH) {
        ("macos", "aarch64") => Ok(&PLATFORMS[0]),
        ("macos", "x86_64") => Ok(&PLATFORMS[1]),
        ("linux", "x86_64") => Ok(&PLATFORMS[2]),
        _ => Err("No automatic installer for this system. Install the tool on PATH.".into()),
    }
}

pub fn directory() -> Result<PathBuf> {
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or("Cannot locate your home directory.")?;
    let base = if cfg!(target_os = "macos") {
        home.join("Library/Application Support/SeaView Rust/Helpers")
    } else {
        env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".local/share"))
            .join("seaview-rs/helpers")
    };
    Ok(base.join(platform()?.name))
}

fn executable(p: &Path) -> bool {
    let Ok(meta) = p.metadata() else { return false };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o111 == 0 {
            return false;
        }
    }
    meta.is_file()
}

#[derive(Debug, Clone)]
pub struct Binary {
    pub path: PathBuf,
    pub managed: bool,
}
impl Binary {
    fn command(&self) -> Command {
        let mut cmd = Command::new(&self.path);
        if self.managed {
            let bin = self.path.parent().unwrap();
            let paths = [
                bin,
                Path::new("/usr/bin"),
                Path::new("/bin"),
                Path::new("/usr/sbin"),
                Path::new("/sbin"),
            ];
            if let Ok(path) = env::join_paths(paths) {
                cmd.env("PATH", path);
            }
            // The MAFFT launcher needs a quoted prefix when the home path contains spaces.
            if self.path.ends_with("mafft") {
                cmd.env(
                    "MAFFT_BINARIES",
                    bin.parent().unwrap().join("libexec/mafft"),
                );
            }
        }
        cmd
    }
}

fn search_path(name: &str, path: &std::ffi::OsStr, fallback: &[&str]) -> Option<PathBuf> {
    let file = format!("{name}{}", env::consts::EXE_SUFFIX);
    env::split_paths(path)
        .chain(fallback.iter().map(PathBuf::from))
        .filter(|p| p.is_absolute())
        .map(|p| p.join(&file))
        .find(|p| executable(p))
}

impl Helper {
    pub const ALL: [Self; 4] = [
        Self::Aligner(Tool::Clustal),
        Self::Aligner(Tool::Muscle),
        Self::Aligner(Tool::Mafft),
        Self::Phyml,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Aligner(t) => t.name(),
            Self::Phyml => "phyml",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Aligner(t) => t.label(),
            Self::Phyml => "PhyML",
        }
    }
    fn active(self, root: &Path) -> PathBuf {
        root.join(format!("{}.active", self.name()))
    }
    fn active_dir(self, root: &Path) -> Option<PathBuf> {
        let id = fs::read_to_string(self.active(root)).ok()?;
        if !id.starts_with("tool-") || !id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-') {
            return None;
        }
        Some(root.join(id))
    }
    fn managed(self, root: &Path) -> Option<Binary> {
        let path = self.active_dir(root)?.join("env/bin").join(self.name());
        executable(&path).then_some(Binary {
            path,
            managed: true,
        })
    }
    pub fn find(self) -> Option<Binary> {
        if let Some(binary) = directory().ok().and_then(|dir| self.managed(&dir)) {
            return Some(binary);
        }
        let path = env::var_os("PATH").unwrap_or_default();
        search_path(
            self.name(),
            &path,
            &["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin"],
        )
        .map(|path| Binary {
            path,
            managed: false,
        })
    }
    pub(crate) fn command(self) -> Result<Command> {
        self.find().map(|b| b.command()).ok_or_else(|| {
            format!(
                "{} is missing. Open Helper Apps to install it.",
                self.label()
            )
        })
    }

    pub fn verify(self, binary: &Binary) -> Result<()> {
        let dir = tempfile::tempdir().map_err(io_error)?;
        let mut cmd = binary.command();
        cmd.arg(if self == Self::Aligner(Tool::Muscle) {
            "-version"
        } else {
            "--version"
        })
        .env("PHYMLMPI", "no")
        .env("PHYMLCPUS", "1")
        .current_dir(dir.path());
        let (status, output) = run(&mut cmd, Duration::from_secs(12))?;
        let text = output.to_ascii_lowercase();
        let valid = match self {
            Self::Aligner(Tool::Muscle) => status.success() && text.contains("muscle 5."),
            Self::Aligner(Tool::Mafft) => status.success() && text.contains("v7."),
            Self::Aligner(Tool::Clustal) => status.success() && text.trim().starts_with("1."),
            // PhyML can return 1 after printing its version.
            Self::Phyml => matches!(status.code(), Some(0 | 1)) && text.contains("phyml version"),
        };
        if valid {
            Ok(())
        } else {
            Err(format!(
                "{} did not report a compatible version. {}",
                self.label(),
                compact(&output)
            ))
        }
    }
}

fn io_error(e: io::Error) -> String {
    e.to_string()
}

fn compact(s: &str) -> String {
    let tail = s
        .lines()
        .rev()
        .find(|s| !s.trim().is_empty())
        .unwrap_or_default();
    tail.chars().take(240).collect()
}

fn run(cmd: &mut Command, timeout: Duration) -> Result<(std::process::ExitStatus, String)> {
    // Use a file so verbose subprocesses can never block on a full pipe.
    use std::io::{Read, Seek, SeekFrom};
    let mut log = tempfile::tempfile().map_err(io_error)?;
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_err(io_error)?)
        .stderr(log.try_clone().map_err(io_error)?)
        .spawn()
        .map_err(io_error)?;
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(io_error)? {
            break status;
        }
        if start.elapsed() >= timeout {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Timed out. Check the connection and try again.".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let offset = log.metadata().map_err(io_error)?.len().saturating_sub(8192);
    log.seek(SeekFrom::Start(offset)).map_err(io_error)?;
    let mut buf = vec![];
    log.read_to_end(&mut buf).map_err(io_error)?;
    Ok((status, String::from_utf8_lossy(&buf).into_owned()))
}

fn checked(cmd: &mut Command, timeout: u64) -> Result<()> {
    let (status, output) = run(cmd, Duration::from_secs(timeout))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{} ({status})", compact(&output)))
    }
}

const VERSION: &str = "2.10.0-0";
fn matches_digest(path: &Path, expected: &str) -> bool {
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    let mut hash = Sha256::new();
    io::copy(&mut file, &mut hash).is_ok() && format!("{:x}", hash.finalize()) == expected
}

pub struct Installer {
    root: PathBuf,
    mamba: PathBuf,
    cache: tempfile::TempDir,
}
impl Installer {
    pub fn new() -> Result<Self> {
        let platform = platform()?;
        let root = directory()?;
        fs::create_dir_all(&root).map_err(io_error)?;
        let mamba = root.join(format!("micromamba-{VERSION}"));
        if !matches_digest(&mamba, platform.digest) {
            let temp = tempfile::NamedTempFile::new_in(&root).map_err(io_error)?;
            let url = format!(
                "https://github.com/mamba-org/micromamba-releases/releases/download/{VERSION}/micromamba-{}",
                platform.name
            );
            let system = Path::new("/usr/bin/curl");
            let curl = if executable(system) {
                system.to_owned()
            } else {
                search_path("curl", &env::var_os("PATH").unwrap_or_default(), &[])
                    .ok_or("The helper installer needs curl on PATH")?
            };
            checked(
                Command::new(curl)
                    .args([
                        "-q",
                        "--proto",
                        "=https",
                        "--fail",
                        "--silent",
                        "--show-error",
                        "--location",
                        "--connect-timeout",
                        "20",
                        "--max-time",
                        "150",
                        "--retry",
                        "1",
                        "--output",
                    ])
                    .arg(temp.path())
                    .arg(url),
                320,
            )
            .map_err(|e| format!("Installer download failed. {e}"))?;
            if !matches_digest(temp.path(), platform.digest) {
                return Err("Installer checksum mismatch. Download discarded.".into());
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                temp.as_file()
                    .set_permissions(fs::Permissions::from_mode(0o700))
                    .map_err(io_error)?;
            }
            temp.persist(&mamba).map_err(|e| e.to_string())?;
        }
        let cache = tempfile::tempdir_in(&root).map_err(io_error)?;
        Ok(Self { root, mamba, cache })
    }

    pub fn install(&self, helper: Helper) -> Result<Binary> {
        let index = Helper::ALL.iter().position(|t| *t == helper).unwrap();
        let spec = self.cache.path().join("packages.txt");
        fs::write(&spec, platform()?.packages[index]).map_err(io_error)?;
        // Conda embeds absolute paths. Keep the prefix in place and publish only its pointer.
        let dir = tempfile::Builder::new()
            .prefix("tool-")
            .tempdir_in(&self.root)
            .map_err(io_error)?;
        let prefix = dir.path().join("env");
        let mut cmd = Command::new(&self.mamba);
        cmd.current_dir(self.cache.path())
            .env("HOME", self.cache.path())
            .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
            .args(["create", "--yes", "--no-rc", "--no-env", "--root-prefix"])
            .arg(self.cache.path().join("cache"))
            .arg("--prefix")
            .arg(&prefix)
            .arg("--file")
            .arg(spec);
        checked(&mut cmd, 600)?;
        let binary = Binary {
            path: prefix.join("bin").join(helper.name()),
            managed: true,
        };
        helper.verify(&binary)?;
        let id = dir.path().file_name().unwrap().to_str().unwrap();
        fs::write(dir.path().join(".seaview-helper"), helper.name()).map_err(io_error)?;
        let previous = helper.active_dir(&self.root);
        crate::write_file(&helper.active(&self.root), id)?;
        let _ = dir.keep();
        // Only retire a prefix owned by this installer after a verified replacement is active.
        if let Some(old) = previous
            && fs::read_to_string(old.join(".seaview-helper"))
                .as_deref()
                .ok()
                == Some(helper.name())
            && !Helper::ALL
                .iter()
                .any(|h| h.active_dir(&self.root).as_ref() == Some(&old))
        {
            let _ = fs::remove_dir_all(old);
        }
        Ok(binary)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn package_lists_have_pinned_urls_and_checksums() {
        for p in PLATFORMS {
            assert_eq!(p.digest.len(), 64);
            for (helper, spec) in Helper::ALL.into_iter().zip(p.packages) {
                let mut lines = spec.lines();
                assert_eq!(lines.next(), Some("@EXPLICIT"));
                let mut found = false;
                for entry in lines {
                    let (url, hash) = entry.split_once('#').unwrap();
                    let path = url.strip_prefix("https://conda.anaconda.org/").unwrap();
                    let (channel, path) = path.split_once('/').unwrap();
                    assert!(matches!(channel, "conda-forge" | "bioconda"));
                    let (platform, file) = path.split_once('/').unwrap();
                    assert!(platform == p.name || platform == "noarch");
                    assert!(file.ends_with(".conda") || file.ends_with(".tar.bz2"));
                    found |= file.starts_with(&format!("{}-", helper.name()));
                    assert_eq!(hash.len(), 64);
                    assert!(hash.bytes().all(|b| b.is_ascii_hexdigit()));
                }
                assert!(found);
            }
        }
    }

    #[test]
    fn corrupted_bootstrap_never_matches_expected_hash() {
        let temp = tempfile::NamedTempFile::new().unwrap();
        fs::write(temp.path(), "abc").unwrap();
        let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(matches_digest(temp.path(), expected));
        fs::write(temp.path(), "abC").unwrap();
        assert!(!matches_digest(temp.path(), expected));
    }

    #[test]
    fn active_path_precedes_fallback_locations() {
        let primary = tempfile::tempdir().unwrap();
        let fallback = tempfile::tempdir().unwrap();
        let file = format!("tool{}", env::consts::EXE_SUFFIX);
        let path = primary.path().as_os_str();
        let dirs = [fallback.path().to_str().unwrap()];
        for dir in [&fallback, &primary] {
            let target = dir.path().join(&file);
            fs::write(&target, b"").unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&target, fs::Permissions::from_mode(0o700)).unwrap();
            }
            assert_eq!(search_path("tool", path, &dirs), Some(target));
        }
    }

    #[cfg(unix)]
    #[test]
    fn only_activate_verified_installs_and_keep_them_on_failure() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let mamba = root.path().join("local installer");
        let h = Helper::Aligner(Tool::Muscle);
        let setup = Installer {
            root: root.path().into(),
            mamba: mamba.clone(),
            cache: tempfile::tempdir_in(root.path()).unwrap(),
        };
        let stub = |version: &str| {
            fs::write(
                &mamba,
                format!(
                    r#"#!/bin/sh
set -eu
while [ "$1" != "--prefix" ]; do shift; done
mkdir -p "$2/bin"
printf '#!/bin/sh\necho muscle {version}\n' > "$2/bin/muscle"
chmod +x "$2/bin/muscle"
"#
                ),
            )
            .unwrap();
            fs::set_permissions(&mamba, fs::Permissions::from_mode(0o700)).unwrap();
        };
        stub("5.3");
        let installed = setup.install(h).unwrap();
        assert_eq!(h.managed(root.path()).unwrap().path, installed.path);
        stub("3.8");
        assert!(setup.install(h).is_err());
        assert_eq!(h.managed(root.path()).unwrap().path, installed.path);
        stub("5.4");
        let replacement = setup.install(h).unwrap();
        assert!(replacement.path.is_file());
        assert!(!installed.path.exists());
        fs::write(h.active(root.path()), "tool-../../elsewhere").unwrap();
        assert!(h.managed(root.path()).is_none());
    }
}
