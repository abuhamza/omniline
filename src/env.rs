use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub trait RuntimeEnv: Sync {
    fn now(&self) -> SystemTime;
    fn home_dir(&self) -> Option<PathBuf>;
    fn config_dir(&self) -> Option<PathBuf>;
    fn cache_dir(&self) -> Option<PathBuf>;
    fn current_dir(&self) -> Option<PathBuf>;
    fn env_var(&self, key: &str) -> Option<String>;

    fn interactive_terminal(&self) -> bool {
        false
    }

    fn binary_path(&self) -> Option<PathBuf> {
        std::env::current_exe().ok()
    }

    /// Stdout of `<path> --version`, or `None` if it cannot be run.
    fn binary_version_output(&self, path: &Path) -> Option<String> {
        let out = std::process::Command::new(path)
            .arg("--version")
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn is_in_path(&self, bin: &str) -> bool {
        let Some(path_var) = self.env_var("PATH") else {
            return false;
        };
        std::env::split_paths(&path_var).any(|dir| {
            let candidate = dir.join(bin);
            #[cfg(windows)]
            {
                candidate.is_file() || dir.join(format!("{bin}.exe")).is_file()
            }
            #[cfg(not(windows))]
            {
                candidate.is_file()
            }
        })
    }
}

pub struct SystemEnv;

impl RuntimeEnv for SystemEnv {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }

    fn home_dir(&self) -> Option<PathBuf> {
        if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
            return Some(PathBuf::from(home));
        }
        #[cfg(windows)]
        {
            if let Some(profile) = std::env::var_os("USERPROFILE").filter(|v| !v.is_empty()) {
                return Some(PathBuf::from(profile));
            }
            if let (Some(drive), Some(path)) = (
                std::env::var_os("HOMEDRIVE").filter(|v| !v.is_empty()),
                std::env::var_os("HOMEPATH").filter(|v| !v.is_empty()),
            ) {
                let mut combined = PathBuf::from(drive);
                combined.push(path);
                return Some(combined);
            }
        }
        None
    }

    fn config_dir(&self) -> Option<PathBuf> {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
            && !xdg.is_empty()
        {
            return Some(PathBuf::from(xdg).join("omniline"));
        }
        #[cfg(windows)]
        if let Some(appdata) = std::env::var_os("APPDATA").filter(|v| !v.is_empty()) {
            return Some(PathBuf::from(appdata).join("omniline"));
        }
        self.home_dir().map(|h| h.join(".config").join("omniline"))
    }

    fn cache_dir(&self) -> Option<PathBuf> {
        if let Some(xdg) = std::env::var_os("XDG_CACHE_HOME")
            && !xdg.is_empty()
        {
            return Some(PathBuf::from(xdg).join("omniline"));
        }
        #[cfg(windows)]
        if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
            return Some(PathBuf::from(local).join("omniline").join("cache"));
        }
        self.home_dir().map(|h| h.join(".cache").join("omniline"))
    }

    fn current_dir(&self) -> Option<PathBuf> {
        std::env::current_dir().ok()
    }

    fn env_var(&self, key: &str) -> Option<String> {
        std::env::var(key).ok()
    }

    fn interactive_terminal(&self) -> bool {
        io::stdin().is_terminal()
            && io::stdout().is_terminal()
            && self.env_var("TERM").as_deref() != Some("dumb")
    }
}
