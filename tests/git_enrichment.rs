mod common;

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use common::{TestEnv, run_cli, strip_ansi};

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_AUTHOR_NAME", "Test User")
        .env("GIT_AUTHOR_EMAIL", "test@example.com")
        .env("GIT_COMMITTER_NAME", "Test User")
        .env("GIT_COMMITTER_EMAIL", "test@example.com")
        .output()
        .expect("spawn git");
    assert!(
        output.status.success(),
        "git {:?} failed in {}: {}",
        args,
        dir.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

fn init_repo(dir: &Path) {
    std::fs::create_dir_all(dir).expect("create repo dir");
    git(dir, &["init", "-b", "main"]);
    std::fs::write(dir.join("README.md"), "line1\nline2\n").expect("write readme");
    git(dir, &["add", "README.md"]);
    git(dir, &["commit", "-m", "initial"]);
}

fn agy_payload_for_cwd(cwd: &Path) -> String {
    serde_json::json!({
        "model": { "id": "m1", "display_name": "Gemini" },
        "workspace": { "current_dir": cwd.to_string_lossy() }
    })
    .to_string()
}

#[test]
fn git_branch_ahead_behind_git_diff_and_repo_render_inside_real_repo() {
    let env = TestEnv::new();
    let remote_dir = env.root.path().join("remote.git");
    std::fs::create_dir_all(&remote_dir).expect("create bare remote");
    git(&remote_dir, &["init", "--bare", "-b", "main"]);

    let repo_dir = env.root.path().join("my-app");
    init_repo(&repo_dir);
    git(
        &repo_dir,
        &["remote", "add", "origin", remote_dir.to_str().unwrap()],
    );
    git(&repo_dir, &["push", "-u", "origin", "main"]);

    // Make a second clone to push 1 commit ahead on origin (so our repo is behind by 1)
    let other_dir = env.root.path().join("other-clone");
    git(
        env.root.path(),
        &[
            "clone",
            remote_dir.to_str().unwrap(),
            other_dir.to_str().unwrap(),
        ],
    );
    std::fs::write(other_dir.join("remote.txt"), "from remote\n").expect("write remote file");
    git(&other_dir, &["add", "remote.txt"]);
    git(&other_dir, &["commit", "-m", "remote commit"]);
    git(&other_dir, &["push", "origin", "main"]);

    // Fetch in our repo and add 2 local commits -> ahead 2, behind 1
    git(&repo_dir, &["fetch", "origin"]);
    std::fs::write(repo_dir.join("a.txt"), "a\n").expect("write a");
    git(&repo_dir, &["add", "a.txt"]);
    git(&repo_dir, &["commit", "-m", "local 1"]);
    std::fs::write(repo_dir.join("b.txt"), "b\n").expect("write b");
    git(&repo_dir, &["add", "b.txt"]);
    git(&repo_dir, &["commit", "-m", "local 2"]);

    // Uncommitted diff: replace line2 and add 2 lines (+3 insertions, -1 deletion)
    std::fs::write(repo_dir.join("README.md"), "line1\nchanged\nline3\nline4\n")
        .expect("modify readme");

    let payload = agy_payload_for_cwd(&repo_dir);
    let res = run_cli(&["render", "--cli", "agy"], &payload, &env);
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);

    let plain = strip_ansi(&res.stdout);
    let lines: Vec<&str> = plain.lines().collect();
    assert_eq!(
        lines.len(),
        2,
        "expected line 1 + repo line, got: {lines:?}"
    );

    assert!(
        lines[0].contains("⎇ main ↑2 ↓1"),
        "missing branch ahead/behind: {}",
        lines[0]
    );
    assert!(
        lines[0].contains("(+3,-1)"),
        "missing git diff stats: {}",
        lines[0]
    );
    assert_eq!(lines[1], "my-app");
}

#[test]
fn git_worktree_identifies_main_repo_and_active_worktree() {
    let env = TestEnv::new();
    let repo_dir = env.root.path().join("omniline-main");
    init_repo(&repo_dir);

    let wt_dir = env.root.path().join("wt-feature");
    git(
        &repo_dir,
        &["worktree", "add", "-b", "feat/wt", wt_dir.to_str().unwrap()],
    );

    let payload = agy_payload_for_cwd(&wt_dir);
    let res = run_cli(&["render", "--cli", "agy"], &payload, &env);
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);

    let plain = strip_ansi(&res.stdout);
    let lines: Vec<&str> = plain.lines().collect();
    assert_eq!(lines.len(), 2, "got: {lines:?}");
    assert!(
        lines[0].contains("⎇ feat/wt"),
        "expected worktree branch: {}",
        lines[0]
    );
    assert_eq!(lines[1], "omniline-main › worktree: wt-feature");
}

#[test]
fn outside_git_repo_hides_git_widgets_and_renders_fish_style_cwd() {
    let env = TestEnv::new();
    env.write_config(
        r#"
lines = [
  ["model", "git_branch", "git_diff", "cwd"],
  ["repo", "worktree"]
]
"#,
    );

    let deep_dir = env
        .root
        .path()
        .join("home")
        .join("Work")
        .join("projects")
        .join(".config")
        .join("omniline");
    std::fs::create_dir_all(&deep_dir).expect("create nested dir");

    let payload = agy_payload_for_cwd(&deep_dir);
    let res = run_cli(&["render", "--cli", "agy"], &payload, &env);
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);

    let plain = strip_ansi(&res.stdout);
    let lines: Vec<&str> = plain.lines().collect();
    assert_eq!(lines.len(), 1, "git-only line must be hidden: {lines:?}");
    assert_eq!(lines[0], "Gemini | ~/W/p/.c/omniline");
}

#[test]
fn ttl_cache_reuses_git_results_within_ttl_and_refreshes_on_expiry_or_state_change() {
    let env = TestEnv::new();
    env.write_config(
        r#"
git_cache_ttl_seconds = 5
lines = [["git_branch", "git_diff"]]
"#,
    );

    let repo_dir = env.root.path().join("cached-repo");
    init_repo(&repo_dir);
    let payload = agy_payload_for_cwd(&repo_dir);

    // T=0: initial clean repo -> populates cache
    env.set_now_unix(1_800_000_000);
    let r1 = run_cli(&["render", "--cli", "agy"], &payload, &env);
    assert_eq!(strip_ansi(&r1.stdout).trim(), "⎇ main");

    // Modify working tree without changing HEAD/index; advance clock by 2s (< 5s TTL)
    std::fs::write(repo_dir.join("README.md"), "line1\nline2\nadded\n").expect("edit file");
    env.advance(Duration::from_secs(2));
    let r2 = run_cli(&["render", "--cli", "agy"], &payload, &env);
    assert_eq!(
        strip_ansi(&r2.stdout).trim(),
        "⎇ main",
        "expected TTL cache hit within 5s window"
    );

    // Advance clock past 5s TTL -> cache expires and fresh diff appears
    env.advance(Duration::from_secs(4));
    let r3 = run_cli(&["render", "--cli", "agy"], &payload, &env);
    assert_eq!(
        strip_ansi(&r3.stdout).trim(),
        "⎇ main | (+1,-0)",
        "expected fresh git diff after TTL expiry"
    );

    // Switch branch immediately WITHOUT advancing clock -> HEAD fingerprint change invalidates cache
    git(&repo_dir, &["checkout", "-b", "feature/fast"]);
    let r4 = run_cli(&["render", "--cli", "agy"], &payload, &env);
    assert_eq!(
        strip_ansi(&r4.stdout).trim(),
        "⎇ feature/fast | (+1,-0)",
        "HEAD change must invalidate cache immediately even within TTL"
    );
}

#[test]
fn bare_repo_linked_worktree_identifies_repo_and_worktree() {
    let env = TestEnv::new();
    let seed_dir = env.root.path().join("seed");
    init_repo(&seed_dir);

    let bare_dir = env.root.path().join("bare-app.git");
    git(
        env.root.path(),
        &[
            "clone",
            "--bare",
            seed_dir.to_str().unwrap(),
            bare_dir.to_str().unwrap(),
        ],
    );

    let wt_dir = env.root.path().join("wt-bare");
    git(
        &bare_dir,
        &[
            "worktree",
            "add",
            "-b",
            "feat/bare",
            wt_dir.to_str().unwrap(),
        ],
    );

    let payload = agy_payload_for_cwd(&wt_dir);
    let res = run_cli(&["render", "--cli", "agy"], &payload, &env);
    assert_eq!(res.code, 0);
    let plain = strip_ansi(&res.stdout);
    let lines: Vec<&str> = plain.lines().collect();
    assert_eq!(lines.len(), 2, "got: {lines:?}");
    assert_eq!(lines[1], "bare-app › worktree: wt-bare");
}

#[test]
fn unborn_repo_counts_both_staged_and_unstaged_edits() {
    let env = TestEnv::new();
    let repo_dir = env.root.path().join("unborn-repo");
    std::fs::create_dir_all(&repo_dir).expect("create dir");
    git(&repo_dir, &["init", "-b", "main"]);
    std::fs::write(repo_dir.join("notes.txt"), "line1\nline2\n").expect("write");
    git(&repo_dir, &["add", "notes.txt"]);
    // Add an unstaged 3rd line after staging
    std::fs::write(repo_dir.join("notes.txt"), "line1\nline2\nline3\n").expect("edit");

    let payload = agy_payload_for_cwd(&repo_dir);
    let res = run_cli(&["render", "--cli", "agy"], &payload, &env);
    assert_eq!(res.code, 0);
    let plain = strip_ansi(&res.stdout);
    assert!(
        plain.contains("⎇ main") && plain.contains("(+3,-0)"),
        "expected unborn branch + staged/unstaged diff (+3,-0): {plain}"
    );
}

#[test]
fn untracked_only_changes_render_an_untracked_count_instead_of_a_bare_star() {
    let env = TestEnv::new();
    env.write_config("lines = [[\"model\", \"git_diff\"]]\ngit_cache_ttl_seconds = 0\n");
    let repo_dir = env.root.path().join("untracked-repo");
    init_repo(&repo_dir);
    std::fs::write(repo_dir.join("new1.txt"), "x\n").expect("write new1");
    std::fs::write(repo_dir.join("new2.txt"), "y\n").expect("write new2");

    let res = run_cli(
        &["render", "--cli", "agy"],
        &agy_payload_for_cwd(&repo_dir),
        &env,
    );
    assert_eq!(res.code, 0, "stderr: {}", res.stderr);
    let plain = strip_ansi(&res.stdout);
    assert!(plain.contains("?2"), "expected untracked count: {plain}");
    assert!(
        !plain.lines().any(|l| l.trim_end().ends_with("| *")),
        "bare star marker is cryptic: {plain}"
    );
}
