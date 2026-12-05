mod common;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use common::{TestEnv, run_cli};
use omniline::env::RuntimeEnv;
use omniline::update::{
    InstallChannel, SemVer, UpdateBackend, detect_install_channel, parse_latest_json,
    parse_release_redirect_url, run_update_with,
};

struct MockBackend {
    latest: Result<SemVer, String>,
    install_result: Result<String, String>,
    fetch_calls: Mutex<usize>,
    install_calls: Mutex<Vec<(SemVer, PathBuf)>>,
}

impl MockBackend {
    fn new(latest: Result<SemVer, String>, install_result: Result<String, String>) -> Self {
        Self {
            latest,
            install_result,
            fetch_calls: Mutex::new(0),
            install_calls: Mutex::new(Vec::new()),
        }
    }

    fn fetch_count(&self) -> usize {
        *self.fetch_calls.lock().unwrap()
    }

    fn installs(&self) -> Vec<(SemVer, PathBuf)> {
        self.install_calls.lock().unwrap().clone()
    }
}

impl UpdateBackend for MockBackend {
    fn fetch_latest_version(&self) -> Result<SemVer, String> {
        *self.fetch_calls.lock().unwrap() += 1;
        self.latest.clone()
    }

    fn install_version(
        &self,
        version: &SemVer,
        install_dir: &Path,
        stdout: &mut dyn Write,
        _stderr: &mut dyn Write,
    ) -> Result<(), String> {
        self.install_calls
            .lock()
            .unwrap()
            .push((*version, install_dir.to_path_buf()));
        match &self.install_result {
            Ok(msg) => {
                let _ = writeln!(stdout, "{msg}");
                Ok(())
            }
            Err(err) => Err(err.clone()),
        }
    }
}

fn create_fake_bin(dir: &Path, name: &str) {
    std::fs::create_dir_all(dir).expect("create bin dir");
    let path = dir.join(name);
    std::fs::write(&path, "#!/bin/sh\nexit 0\n").expect("write fake bin");
}

#[test]
fn semver_parsing_and_ordering() {
    let v010 = SemVer::parse("0.1.0").unwrap();
    let v011 = SemVer::parse("v0.1.1").unwrap();
    let v020 = SemVer::parse(" 0.2.0\n").unwrap();
    let v0100 = SemVer::parse("v0.10.0").unwrap();
    let v100 = SemVer::parse("1.0.0").unwrap();

    assert!(v010 < v011);
    assert!(v011 < v020);
    assert!(v020 < v0100);
    assert!(v0100 < v100);
    assert_eq!(v011.to_string(), "0.1.1");
    assert_eq!(v011.tag(), "v0.1.1");

    assert!(SemVer::parse("0.1").is_err());
    assert!(SemVer::parse("v0.1.0-rc.1").is_err());
    assert!(SemVer::parse("latest").is_err());
    assert!(SemVer::parse("").is_err());
}

#[test]
fn parse_latest_json_and_redirect_url() {
    let ver = parse_latest_json(
        r#"{"version":"0.2.3","tag":"v0.2.3","release_url":"https://github.com/abuhamza/omniline/releases/tag/v0.2.3"}"#,
    )
    .unwrap();
    assert_eq!(ver, SemVer::parse("0.2.3").unwrap());

    let tag_only = parse_latest_json(r#"{"tag":"v0.3.0"}"#).unwrap();
    assert_eq!(tag_only, SemVer::parse("0.3.0").unwrap());

    assert!(parse_latest_json(r#"{}"#).is_err());
    assert!(parse_latest_json(r#"{"version":"0.2.0-beta.1"}"#).is_err());
    assert!(parse_latest_json("not json").is_err());

    let redirected =
        parse_release_redirect_url("https://github.com/abuhamza/omniline/releases/tag/v0.4.1\n")
            .unwrap();
    assert_eq!(redirected, SemVer::parse("0.4.1").unwrap());

    assert!(parse_release_redirect_url("https://github.com/abuhamza/omniline/releases").is_err());
    assert!(
        parse_release_redirect_url("https://github.com/abuhamza/omniline/releases/tag/0.4.1")
            .is_err()
    );
}

#[test]
fn detect_install_channels_across_platforms() {
    let env = TestEnv::new();
    let home = env.home_dir().unwrap();

    assert_eq!(
        detect_install_channel(&home.join(".local/bin/omniline"), &env),
        InstallChannel::Standalone
    );
    assert_eq!(
        detect_install_channel(Path::new("/usr/local/bin/omniline"), &env),
        InstallChannel::Standalone
    );
    assert_eq!(
        detect_install_channel(Path::new(r"C:\Users\dev\.local\bin\omniline.exe"), &env),
        InstallChannel::Standalone
    );

    assert_eq!(
        detect_install_channel(Path::new("/opt/homebrew/bin/omniline"), &env),
        InstallChannel::Homebrew
    );
    assert_eq!(
        detect_install_channel(
            Path::new("/usr/local/Cellar/omniline/0.1.0/bin/omniline"),
            &env
        ),
        InstallChannel::Homebrew
    );
    assert_eq!(
        detect_install_channel(
            Path::new("/home/linuxbrew/.linuxbrew/Cellar/omniline/0.1.0/bin/omniline"),
            &env
        ),
        InstallChannel::Homebrew
    );

    assert_eq!(
        detect_install_channel(
            Path::new(r"C:\Users\dev\scoop\apps\omniline\current\omniline.exe"),
            &env
        ),
        InstallChannel::Scoop
    );
    assert_eq!(
        detect_install_channel(Path::new(r"C:\Users\dev\scoop\shims\omniline.exe"), &env),
        InstallChannel::Scoop
    );

    assert_eq!(
        detect_install_channel(&home.join(".cargo/bin/omniline"), &env),
        InstallChannel::Cargo
    );

    let custom_cargo_env = TestEnv::new().with_var("CARGO_HOME", "/custom/cargo");
    assert_eq!(
        detect_install_channel(Path::new("/custom/cargo/bin/omniline"), &custom_cargo_env),
        InstallChannel::Cargo
    );

    let apt_bin = tempfile::TempDir::new().unwrap();
    create_fake_bin(apt_bin.path(), "dpkg");
    let apt_env = TestEnv::new().with_var("PATH", apt_bin.path().to_str().unwrap());
    assert_eq!(
        detect_install_channel(Path::new("/usr/bin/omniline"), &apt_env),
        InstallChannel::Apt
    );

    let dnf_bin = tempfile::TempDir::new().unwrap();
    create_fake_bin(dnf_bin.path(), "dnf");
    let dnf_env = TestEnv::new().with_var("PATH", dnf_bin.path().to_str().unwrap());
    assert_eq!(
        detect_install_channel(Path::new("/usr/bin/omniline"), &dnf_env),
        InstallChannel::Dnf
    );

    assert_eq!(
        detect_install_channel(Path::new("/usr/bin/omniline"), &env),
        InstallChannel::SystemPackage
    );
}

#[test]
fn update_skips_install_when_already_up_to_date_or_ahead() {
    let env = TestEnv::new();
    let bin_path = env.home_dir().unwrap().join(".local/bin/omniline");
    let env = env.with_binary(bin_path);

    for (current, latest) in [("0.1.0", "0.1.0"), ("0.2.0", "0.1.0")] {
        let backend = MockBackend::new(Ok(SemVer::parse(latest).unwrap()), Ok(String::new()));
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();

        let code = run_update_with(current, &backend, &mut stdout, &mut stderr, &env);
        assert_eq!(code, 0, "stderr: {}", String::from_utf8_lossy(&stderr));
        assert!(
            String::from_utf8_lossy(&stdout)
                .contains(&format!("omniline is already up to date (v{current})"))
        );
        assert_eq!(backend.fetch_count(), 1);
        assert!(backend.installs().is_empty());
    }
}

#[test]
fn update_installs_newer_version_into_current_binary_directory() {
    let custom_dir = tempfile::TempDir::new().unwrap();
    let bin_path = custom_dir.path().join("omniline");
    let env = TestEnv::new().with_binary(&bin_path);

    let backend = MockBackend::new(
        Ok(SemVer::parse("0.2.0").unwrap()),
        Ok(format!(
            "Installed omniline 0.2.0 in {}",
            custom_dir.path().display()
        )),
    );
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();

    let code = run_update_with("0.1.0", &backend, &mut stdout, &mut stderr, &env);
    assert_eq!(code, 0, "stderr: {}", String::from_utf8_lossy(&stderr));

    let out = String::from_utf8(stdout).unwrap();
    assert!(
        out.contains("Updating omniline from v0.1.0 to v0.2.0..."),
        "{out}"
    );
    assert!(out.contains("Installed omniline 0.2.0"), "{out}");
    assert_eq!(
        backend.installs(),
        vec![(
            SemVer::parse("0.2.0").unwrap(),
            custom_dir.path().to_path_buf()
        )]
    );
}

#[test]
fn update_refuses_package_manager_installs_without_network() {
    let env = TestEnv::new().with_binary("/opt/homebrew/bin/omniline");
    let backend = MockBackend::new(Ok(SemVer::parse("0.2.0").unwrap()), Ok(String::new()));
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();

    let code = run_update_with("0.1.0", &backend, &mut stdout, &mut stderr, &env);
    assert_eq!(code, 1);
    assert!(String::from_utf8_lossy(&stderr).contains("brew upgrade omniline"));
    assert_eq!(backend.fetch_count(), 0);
    assert!(backend.installs().is_empty());

    // Also verify full CLI subcommand wiring through `omniline update`
    let cli_res = run_cli(&["update"], "", &env);
    assert_eq!(cli_res.code, 1);
    assert!(cli_res.stderr.contains("brew upgrade omniline"));
}

#[test]
fn detect_npm_and_npx_channels() {
    let env = TestEnv::new();
    assert_eq!(
        detect_install_channel(
            Path::new("/usr/local/lib/node_modules/omniline/vendor/omniline"),
            &env
        ),
        InstallChannel::Npm
    );
    assert_eq!(
        detect_install_channel(
            Path::new(
                r"C:\Users\dev\AppData\Roaming\npm\node_modules\omniline\vendor\omniline.exe"
            ),
            &env
        ),
        InstallChannel::Npm
    );
    assert_eq!(
        detect_install_channel(
            Path::new("/home/dev/.npm/_npx/0a1b2c/node_modules/omniline/vendor/omniline"),
            &env
        ),
        InstallChannel::Npx
    );
    assert_eq!(
        detect_install_channel(
            Path::new(
                r"C:\Users\dev\AppData\Local\npm-cache\_npx\0a1b2c\node_modules\omniline\vendor\omniline.exe"
            ),
            &env
        ),
        InstallChannel::Npx
    );
}

#[test]
fn update_refuses_npm_and_npx_installs_without_network() {
    for (bin, hint) in [
        (
            "/usr/local/lib/node_modules/omniline/vendor/omniline",
            "npm install -g omniline@latest",
        ),
        (
            "/home/dev/.npm/_npx/0a1b2c/node_modules/omniline/vendor/omniline",
            "npx omniline@latest install",
        ),
    ] {
        let env = TestEnv::new().with_binary(bin);
        let backend = MockBackend::new(Ok(SemVer::parse("0.2.0").unwrap()), Ok(String::new()));
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();

        let code = run_update_with("0.1.0", &backend, &mut stdout, &mut stderr, &env);
        assert_eq!(code, 1);
        assert!(
            String::from_utf8_lossy(&stderr).contains(hint),
            "stderr: {}",
            String::from_utf8_lossy(&stderr)
        );
        assert_eq!(backend.fetch_count(), 0);
        assert!(backend.installs().is_empty());
    }
}

#[test]
fn update_reports_fetch_and_install_failures_cleanly() {
    let env = TestEnv::new().with_binary("/tmp/omniline-custom/omniline");

    let fetch_fail = MockBackend::new(Err("network unreachable".to_string()), Ok(String::new()));
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    assert_eq!(
        run_update_with("0.1.0", &fetch_fail, &mut stdout, &mut stderr, &env),
        1
    );
    assert!(String::from_utf8_lossy(&stderr).contains("network unreachable"));
    assert!(fetch_fail.installs().is_empty());

    let install_fail = MockBackend::new(
        Ok(SemVer::parse("0.2.0").unwrap()),
        Err("checksum mismatch".to_string()),
    );
    stdout.clear();
    stderr.clear();
    assert_eq!(
        run_update_with("0.1.0", &install_fail, &mut stdout, &mut stderr, &env),
        1
    );
    assert!(String::from_utf8_lossy(&stderr).contains("checksum mismatch"));
    assert_eq!(install_fail.installs().len(), 1);
}

#[test]
fn update_cli_accepts_no_extra_arguments() {
    let env = TestEnv::new();
    let help = run_cli(&["update", "--help"], "", &env);
    assert_eq!(help.code, 0);
    assert!(
        help.stdout
            .contains("Update omniline to the latest release")
    );

    let bad = run_cli(&["update", "--version", "v0.2.0"], "", &env);
    assert_ne!(bad.code, 0);
}
