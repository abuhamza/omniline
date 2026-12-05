use std::fmt;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Deserialize;

use crate::env::RuntimeEnv;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const LATEST_JSON_URL: &str = "https://abuhamza.github.io/omniline/latest.json";
pub const GITHUB_LATEST_RELEASE_URL: &str = "https://github.com/abuhamza/omniline/releases/latest";
const GITHUB_RELEASE_TAG_PREFIX: &str = "https://github.com/abuhamza/omniline/releases/tag/";

#[cfg(not(windows))]
const INSTALL_SH_URL: &str = "https://abuhamza.github.io/omniline/install.sh";
#[cfg(windows)]
const INSTALL_PS1_URL: &str = "https://abuhamza.github.io/omniline/install.ps1";

static TEMP_DIR_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl SemVer {
    pub fn parse(raw: &str) -> Result<Self, String> {
        let trimmed = raw.trim();
        let without_v = trimmed.strip_prefix('v').unwrap_or(trimmed);
        let mut parts = without_v.split('.');
        let major_s = parts
            .next()
            .ok_or_else(|| format!("invalid version '{trimmed}'"))?;
        let minor_s = parts
            .next()
            .ok_or_else(|| format!("invalid version '{trimmed}'"))?;
        let patch_s = parts
            .next()
            .ok_or_else(|| format!("invalid version '{trimmed}'"))?;
        if parts.next().is_some()
            || major_s.is_empty()
            || minor_s.is_empty()
            || patch_s.is_empty()
            || !major_s.bytes().all(|b| b.is_ascii_digit())
            || !minor_s.bytes().all(|b| b.is_ascii_digit())
            || !patch_s.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(format!("expected stable version X.Y.Z, got '{trimmed}'"));
        }
        let major = major_s
            .parse::<u64>()
            .map_err(|_| format!("invalid version '{trimmed}'"))?;
        let minor = minor_s
            .parse::<u64>()
            .map_err(|_| format!("invalid version '{trimmed}'"))?;
        let patch = patch_s
            .parse::<u64>()
            .map_err(|_| format!("invalid version '{trimmed}'"))?;
        Ok(Self {
            major,
            minor,
            patch,
        })
    }

    pub fn tag(&self) -> String {
        format!("v{self}")
    }
}

impl fmt::Display for SemVer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, Deserialize)]
struct LatestReleaseManifest {
    version: Option<String>,
    tag: Option<String>,
}

pub fn parse_latest_json(raw: &str) -> Result<SemVer, String> {
    let manifest: LatestReleaseManifest = serde_json::from_str(raw)
        .map_err(|err| format!("failed to parse latest release metadata: {err}"))?;
    let raw_ver = manifest
        .version
        .as_deref()
        .or(manifest.tag.as_deref())
        .ok_or_else(|| "latest release metadata is missing 'version' and 'tag'".to_string())?;
    SemVer::parse(raw_ver)
}

pub fn parse_release_redirect_url(effective_url: &str) -> Result<SemVer, String> {
    let trimmed = effective_url.trim();
    let tail = trimmed
        .strip_prefix(GITHUB_RELEASE_TAG_PREFIX)
        .ok_or_else(|| format!("could not determine latest release from '{trimmed}'"))?;
    let tag = tail.split(['?', '#', '/']).next().unwrap_or("").trim();
    if !tag.starts_with('v') {
        return Err(format!("expected release tag vX.Y.Z, got '{tag}'"));
    }
    SemVer::parse(tag)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallChannel {
    Standalone,
    Homebrew,
    Apt,
    Dnf,
    SystemPackage,
    Scoop,
    Cargo,
    Npm,
    Npx,
}

impl InstallChannel {
    pub fn upgrade_hint(self) -> Option<&'static str> {
        match self {
            Self::Standalone => None,
            Self::Homebrew => {
                Some("omniline is managed by Homebrew. Update with:\n  brew upgrade omniline")
            }
            Self::Apt => Some(
                "omniline is managed by APT. Update with:\n  sudo apt update && sudo apt upgrade omniline",
            ),
            Self::Dnf => {
                Some("omniline is managed by DNF. Update with:\n  sudo dnf upgrade omniline")
            }
            Self::SystemPackage => Some(
                "omniline is managed by your system package manager. Update it through your package manager.",
            ),
            Self::Scoop => {
                Some("omniline is managed by Scoop. Update with:\n  scoop update omniline")
            }
            Self::Cargo => Some(
                "omniline was installed with Cargo. Update with:\n  cargo binstall omniline  (or: cargo install omniline)",
            ),
            Self::Npm => Some(
                "omniline was installed with npm. Update with:\n  npm install -g omniline@latest",
            ),
            Self::Npx => Some(
                "omniline is running from the npx cache. Install a stable copy with:\n  npx omniline@latest install",
            ),
        }
    }
}

fn normalize_path_lower(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase()
}

pub fn detect_install_channel(bin_path: &Path, env: &dyn RuntimeEnv) -> InstallChannel {
    let mut candidates = Vec::with_capacity(2);
    if let Ok(canon) = std::fs::canonicalize(bin_path) {
        candidates.push(canon);
    }
    candidates.push(bin_path.to_path_buf());

    let cargo_bin_prefix = env
        .env_var("CARGO_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| env.home_dir().map(|h| h.join(".cargo")))
        .map(|base| {
            let mut s = normalize_path_lower(&base.join("bin"));
            if !s.ends_with('/') {
                s.push('/');
            }
            s
        });

    for candidate in &candidates {
        let norm = normalize_path_lower(candidate);

        if norm.contains("/cellar/omniline/")
            || norm.contains("/homebrew/cellar/")
            || norm.contains("/opt/homebrew/")
            || norm.contains("/linuxbrew/")
        {
            return InstallChannel::Homebrew;
        }

        if norm.contains("/node_modules/omniline/vendor/") {
            if norm.contains("/_npx/") {
                return InstallChannel::Npx;
            }
            return InstallChannel::Npm;
        }

        if norm.contains("/scoop/apps/omniline/") || norm.contains("/scoop/shims/") {
            return InstallChannel::Scoop;
        }

        if norm.contains("/.cargo/bin/")
            || cargo_bin_prefix
                .as_deref()
                .is_some_and(|prefix| norm.starts_with(prefix))
        {
            return InstallChannel::Cargo;
        }

        if norm == "/usr/bin/omniline" || norm == "/bin/omniline" {
            if env.is_in_path("dpkg") || env.is_in_path("apt-get") {
                return InstallChannel::Apt;
            }
            if env.is_in_path("dnf") || env.is_in_path("rpm") {
                return InstallChannel::Dnf;
            }
            return InstallChannel::SystemPackage;
        }
    }

    InstallChannel::Standalone
}

pub trait UpdateBackend {
    fn fetch_latest_version(&self) -> Result<SemVer, String>;
    fn install_version(
        &self,
        version: &SemVer,
        install_dir: &Path,
        stdout: &mut dyn Write,
        stderr: &mut dyn Write,
    ) -> Result<(), String>;
}

pub struct SystemUpdateBackend;

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn create(prefix: &str) -> Result<Self, String> {
        let base = std::env::temp_dir();
        let pid = std::process::id();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);

        for _ in 0..32 {
            let seq = TEMP_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
            let candidate = base.join(format!("{prefix}-{pid}-{nanos}-{seq}"));
            match std::fs::create_dir(&candidate) {
                Ok(()) => return Ok(Self { path: candidate }),
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(err) => {
                    return Err(format!(
                        "failed to create temporary directory {}: {err}",
                        candidate.display()
                    ));
                }
            }
        }
        Err("failed to allocate a unique temporary directory".to_string())
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[cfg(not(windows))]
fn run_curl(args: &[&str]) -> Result<String, String> {
    let output = Command::new("curl")
        .args(["--proto", "=https", "--proto-redir", "=https", "-fsSL"])
        .args(args)
        .output()
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                "curl is required to update omniline".to_string()
            } else {
                format!("failed to invoke curl: {err}")
            }
        })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if stderr.is_empty() {
            return Err(format!("curl exited with status {}", output.status));
        }
        return Err(stderr);
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(windows)]
fn run_powershell(script: &str) -> Result<String, String> {
    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .output()
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                "powershell is required to update omniline".to_string()
            } else {
                format!("failed to invoke powershell: {err}")
            }
        })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if stderr.is_empty() {
            return Err(format!("powershell exited with status {}", output.status));
        }
        return Err(stderr);
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(windows)]
fn cleanup_stale_windows_backups(install_dir: &Path) {
    let Ok(entries) = std::fs::read_dir(install_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with("omniline.exe.") && name_str.ends_with(".old") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

impl UpdateBackend for SystemUpdateBackend {
    #[cfg(not(windows))]
    fn fetch_latest_version(&self) -> Result<SemVer, String> {
        let primary_err = match run_curl(&[
            "--connect-timeout",
            "10",
            "--max-time",
            "20",
            LATEST_JSON_URL,
        ]) {
            Ok(body) => match parse_latest_json(&body) {
                Ok(ver) => return Ok(ver),
                Err(err) => err,
            },
            Err(err) => err,
        };

        let effective = run_curl(&[
            "--connect-timeout",
            "10",
            "--max-time",
            "20",
            "-o",
            "/dev/null",
            "-w",
            "%{url_effective}",
            GITHUB_LATEST_RELEASE_URL,
        ])
        .map_err(|fallback_err| {
            format!("unable to check for updates ({primary_err}; fallback failed: {fallback_err})")
        })?;

        parse_release_redirect_url(&effective)
    }

    #[cfg(windows)]
    fn fetch_latest_version(&self) -> Result<SemVer, String> {
        let primary_script = format!(
            "$ErrorActionPreference='Stop'; \
             [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12; \
             (Invoke-WebRequest -UseBasicParsing -TimeoutSec 20 -Uri '{LATEST_JSON_URL}').Content"
        );
        let primary_err = match run_powershell(&primary_script) {
            Ok(body) => match parse_latest_json(&body) {
                Ok(ver) => return Ok(ver),
                Err(err) => err,
            },
            Err(err) => err,
        };

        let fallback_script = format!(
            "$ErrorActionPreference='Stop'; \
             [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12; \
             $req = [System.Net.WebRequest]::Create('{GITHUB_LATEST_RELEASE_URL}'); \
             $req.Timeout = 20000; \
             $resp = $req.GetResponse(); \
             try {{ $resp.ResponseUri.AbsoluteUri }} finally {{ $resp.Dispose() }}"
        );
        let effective = run_powershell(&fallback_script).map_err(|fallback_err| {
            format!("unable to check for updates ({primary_err}; fallback failed: {fallback_err})")
        })?;

        parse_release_redirect_url(&effective)
    }

    #[cfg(not(windows))]
    fn install_version(
        &self,
        version: &SemVer,
        install_dir: &Path,
        stdout: &mut dyn Write,
        stderr: &mut dyn Write,
    ) -> Result<(), String> {
        let tmp = TempDirGuard::create("omniline-update")?;
        let script_path = tmp.path().join("install.sh");
        let script_str = script_path.to_string_lossy().into_owned();

        run_curl(&[
            "--connect-timeout",
            "10",
            "--max-time",
            "60",
            "-o",
            &script_str,
            INSTALL_SH_URL,
        ])
        .map_err(|err| format!("failed to download installer script: {err}"))?;

        let tag = version.tag();
        let output = Command::new("sh")
            .arg(&script_path)
            .arg(&tag)
            .env("OMNILINE_INSTALL_DIR", install_dir)
            .env("OMNILINE_VERSION", &tag)
            .output()
            .map_err(|err| format!("failed to run installer script: {err}"))?;

        if !output.stdout.is_empty() {
            let _ = stdout.write_all(&output.stdout);
        }
        if !output.stderr.is_empty() {
            let _ = stderr.write_all(&output.stderr);
        }

        if !output.status.success() {
            return Err(format!("installer exited with status {}", output.status));
        }
        Ok(())
    }

    #[cfg(windows)]
    fn install_version(
        &self,
        version: &SemVer,
        install_dir: &Path,
        stdout: &mut dyn Write,
        stderr: &mut dyn Write,
    ) -> Result<(), String> {
        cleanup_stale_windows_backups(install_dir);

        let tmp = TempDirGuard::create("omniline-update")?;
        let script_path = tmp.path().join("install.ps1");
        let escaped_path = script_path.to_string_lossy().replace('\'', "''");
        let download_script = format!(
            "$ErrorActionPreference='Stop'; \
             [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12; \
             Invoke-WebRequest -UseBasicParsing -TimeoutSec 60 -Uri '{INSTALL_PS1_URL}' -OutFile '{escaped_path}'"
        );
        run_powershell(&download_script)
            .map_err(|err| format!("failed to download installer script: {err}"))?;

        let tag = version.tag();
        let output = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ])
            .arg(&script_path)
            .env("OMNILINE_INSTALL_DIR", install_dir)
            .env("OMNILINE_VERSION", &tag)
            .env("OMNILINE_NO_MODIFY_PATH", "1")
            .output()
            .map_err(|err| format!("failed to run installer script: {err}"))?;

        if !output.stdout.is_empty() {
            let _ = stdout.write_all(&output.stdout);
        }
        if !output.stderr.is_empty() {
            let _ = stderr.write_all(&output.stderr);
        }

        if !output.status.success() {
            return Err(format!("installer exited with status {}", output.status));
        }
        Ok(())
    }
}

pub fn run_update<W: Write, E: Write>(stdout: &mut W, stderr: &mut E, env: &dyn RuntimeEnv) -> i32 {
    run_update_with(CURRENT_VERSION, &SystemUpdateBackend, stdout, stderr, env)
}

pub fn run_update_with<W: Write, E: Write>(
    current_version_str: &str,
    backend: &dyn UpdateBackend,
    stdout: &mut W,
    stderr: &mut E,
    env: &dyn RuntimeEnv,
) -> i32 {
    let Some(bin_path) = env.binary_path() else {
        let _ = writeln!(stderr, "omniline: unable to determine omniline binary path");
        return 1;
    };

    let channel = detect_install_channel(&bin_path, env);
    if let Some(hint) = channel.upgrade_hint() {
        let _ = writeln!(stderr, "{hint}");
        return 1;
    }

    let Some(install_dir) = bin_path.parent().filter(|p| !p.as_os_str().is_empty()) else {
        let _ = writeln!(
            stderr,
            "omniline: unable to determine install directory from {}",
            bin_path.display()
        );
        return 1;
    };

    let current = match SemVer::parse(current_version_str) {
        Ok(v) => v,
        Err(msg) => {
            let _ = writeln!(stderr, "omniline: {msg}");
            return 1;
        }
    };

    let latest = match backend.fetch_latest_version() {
        Ok(v) => v,
        Err(msg) => {
            let _ = writeln!(stderr, "omniline: {msg}");
            return 1;
        }
    };

    if latest <= current {
        let _ = writeln!(stdout, "omniline is already up to date (v{current}).");
        return 0;
    }

    let _ = writeln!(stdout, "Updating omniline from v{current} to v{latest}...");
    if let Err(msg) = backend.install_version(&latest, install_dir, stdout, stderr) {
        let _ = writeln!(stderr, "omniline: update failed: {msg}");
        return 1;
    }

    0
}
