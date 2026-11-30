use std::path::PathBuf;
use std::time::SystemTime;

pub trait RuntimeEnv: Sync {
    fn now(&self) -> SystemTime;
    fn home_dir(&self) -> Option<PathBuf>;
    fn config_dir(&self) -> Option<PathBuf>;
    fn cache_dir(&self) -> Option<PathBuf>;
    fn current_dir(&self) -> Option<PathBuf>;
    fn env_var(&self, key: &str) -> Option<String>;

    fn binary_path(&self) -> Option<PathBuf> {
        std::env::current_exe().ok()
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
        std::env::var_os("HOME").map(PathBuf::from)
    }

    fn config_dir(&self) -> Option<PathBuf> {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
            && !xdg.is_empty()
        {
            return Some(PathBuf::from(xdg).join("omniline"));
        }
        self.home_dir().map(|h| h.join(".config").join("omniline"))
    }

    fn cache_dir(&self) -> Option<PathBuf> {
        if let Some(xdg) = std::env::var_os("XDG_CACHE_HOME")
            && !xdg.is_empty()
        {
            return Some(PathBuf::from(xdg).join("omniline"));
        }
        self.home_dir().map(|h| h.join(".cache").join("omniline"))
    }

    fn current_dir(&self) -> Option<PathBuf> {
        std::env::current_dir().ok()
    }

    fn env_var(&self, key: &str) -> Option<String> {
        std::env::var(key).ok()
    }
}
