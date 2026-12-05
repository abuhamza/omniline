use std::collections::HashMap;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use omniline::env::RuntimeEnv;
use tempfile::TempDir;

pub struct TestEnv {
    pub root: TempDir,
    now: Mutex<SystemTime>,
    cwd: PathBuf,
    vars: HashMap<String, String>,
    binary_path: PathBuf,
    binary_versions: HashMap<PathBuf, String>,
}

impl TestEnv {
    pub fn new() -> Self {
        let root = TempDir::new().expect("create temp dir");
        let home = root.path().join("home");
        std::fs::create_dir_all(&home).expect("create home dir");
        Self {
            cwd: home.clone(),
            root,
            now: Mutex::new(UNIX_EPOCH + Duration::from_secs(1_796_000_000)),
            vars: HashMap::new(),
            binary_path: PathBuf::from("/usr/local/bin/omniline"),
            binary_versions: HashMap::new(),
        }
    }

    #[allow(dead_code)]
    pub fn with_binary_version(mut self, path: impl Into<PathBuf>, output: &str) -> Self {
        self.binary_versions.insert(path.into(), output.to_string());
        self
    }

    #[allow(dead_code)]
    pub fn with_binary(mut self, path: impl Into<PathBuf>) -> Self {
        self.binary_path = path.into();
        self
    }

    #[allow(dead_code)]
    pub fn set_now_unix(&self, unix_secs: u64) {
        *self.now.lock().expect("clock lock") = UNIX_EPOCH + Duration::from_secs(unix_secs);
    }

    #[allow(dead_code)]
    pub fn advance(&self, delta: Duration) {
        let mut guard = self.now.lock().expect("clock lock");
        *guard += delta;
    }

    #[allow(dead_code)]
    pub fn with_var(mut self, key: &str, value: &str) -> Self {
        self.vars.insert(key.to_string(), value.to_string());
        self
    }

    #[allow(dead_code)]
    pub fn write_config(&self, toml_content: &str) -> PathBuf {
        let dir = self.config_dir().expect("config dir");
        std::fs::create_dir_all(&dir).expect("create config dir");
        let path = dir.join("config.toml");
        std::fs::write(&path, toml_content).expect("write config.toml");
        path
    }
}

impl RuntimeEnv for TestEnv {
    fn now(&self) -> SystemTime {
        *self.now.lock().expect("clock lock")
    }

    fn home_dir(&self) -> Option<PathBuf> {
        Some(self.root.path().join("home"))
    }

    fn config_dir(&self) -> Option<PathBuf> {
        Some(
            self.root
                .path()
                .join("home")
                .join(".config")
                .join("omniline"),
        )
    }

    fn cache_dir(&self) -> Option<PathBuf> {
        Some(
            self.root
                .path()
                .join("home")
                .join(".cache")
                .join("omniline"),
        )
    }

    fn current_dir(&self) -> Option<PathBuf> {
        Some(self.cwd.clone())
    }

    fn env_var(&self, key: &str) -> Option<String> {
        self.vars.get(key).cloned()
    }

    fn binary_path(&self) -> Option<PathBuf> {
        Some(self.binary_path.clone())
    }

    fn binary_version_output(&self, path: &std::path::Path) -> Option<String> {
        self.binary_versions.get(path).cloned()
    }
}

#[allow(dead_code)]
pub struct RunResult {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

#[allow(dead_code)]
pub fn run_cli(args: &[&str], stdin: &str, env: &dyn RuntimeEnv) -> RunResult {
    let mut full_args = Vec::with_capacity(args.len() + 1);
    full_args.push("omniline");
    full_args.extend_from_slice(args);
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let code = omniline::run(
        full_args,
        Cursor::new(stdin.as_bytes()),
        &mut stdout,
        &mut stderr,
        env,
    );
    RunResult {
        code,
        stdout: String::from_utf8(stdout).expect("utf8 stdout"),
        stderr: String::from_utf8(stderr).expect("utf8 stderr"),
    }
}

#[allow(dead_code)]
pub fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for next in chars.by_ref() {
                if next.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}
