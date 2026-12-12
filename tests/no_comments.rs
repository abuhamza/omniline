use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
struct CommentRatchet {
    files: BTreeMap<String, usize>,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct RatchetReport {
    violations: Vec<String>,
    tightenable: Vec<String>,
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn shebang_end(bytes: &[u8]) -> usize {
    let start = if bytes.starts_with(b"\xEF\xBB\xBF") {
        3
    } else {
        0
    };
    if !bytes[start..].starts_with(b"#!") {
        return start;
    }
    let mut pos = start + 2;
    while pos < bytes.len() && matches!(bytes[pos], b' ' | b'\t') {
        pos += 1;
    }
    if pos < bytes.len() && bytes[pos] == b'[' {
        return start;
    }
    while pos < bytes.len() && bytes[pos] != b'\n' {
        pos += 1;
    }
    pos
}

fn raw_string_hashes(bytes: &[u8], start: usize) -> Option<(usize, usize)> {
    if start > 0 && is_ident_byte(bytes[start - 1]) {
        return None;
    }
    let r_pos = match bytes[start] {
        b'r' => start,
        b'b' | b'c' if start + 1 < bytes.len() && bytes[start + 1] == b'r' => start + 1,
        _ => return None,
    };
    let mut pos = r_pos + 1;
    while pos < bytes.len() && bytes[pos] == b'#' {
        pos += 1;
    }
    if pos < bytes.len() && bytes[pos] == b'"' {
        Some((pos - (r_pos + 1), pos + 1))
    } else {
        None
    }
}

fn skip_char_literal(source: &str, start: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    if start + 2 >= bytes.len() {
        return None;
    }
    if bytes[start + 1] == b'\\' {
        let mut pos = start + 2;
        if pos < bytes.len() && bytes[pos] != b'\n' {
            pos += 1;
        }
        while pos < bytes.len() && bytes[pos] != b'\'' && bytes[pos] != b'\n' {
            pos += 1;
        }
        if pos < bytes.len() && bytes[pos] == b'\'' {
            return Some(pos + 1);
        }
        return None;
    }
    let ch = source[start + 1..].chars().next()?;
    if ch == '\n' || ch == '\'' {
        return None;
    }
    let end = start + 1 + ch.len_utf8();
    if end < bytes.len() && bytes[end] == b'\'' {
        Some(end + 1)
    } else {
        None
    }
}

fn line_has_unsafe_keyword(line: &str) -> bool {
    let bytes = line.as_bytes();
    let needle = b"unsafe";
    let mut i = 0;
    while i + needle.len() <= bytes.len() {
        if &bytes[i..i + needle.len()] == needle {
            let before_ok = i == 0 || !is_ident_byte(bytes[i - 1]);
            let after_ok =
                i + needle.len() == bytes.len() || !is_ident_byte(bytes[i + needle.len()]);
            if before_ok && after_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn is_standalone_safety_line(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed
        .strip_prefix("// SAFETY:")
        .is_some_and(|rest| !rest.trim().is_empty())
}

fn is_exempt_safety_comment(source_lines: &[&str], line_num: usize) -> bool {
    let idx = line_num - 1;
    if !is_standalone_safety_line(source_lines[idx]) {
        return false;
    }
    for &next in &source_lines[idx + 1..] {
        let trimmed = next.trim();
        if trimmed.is_empty() || is_standalone_safety_line(trimmed) {
            continue;
        }
        return line_has_unsafe_keyword(trimmed);
    }
    false
}

fn commented_lines(source: &str) -> BTreeSet<usize> {
    let source_lines: Vec<&str> = source.lines().collect();
    let bytes = source.as_bytes();
    let len = bytes.len();
    let mut i = shebang_end(bytes);
    let mut line = 1usize;
    let mut lines = BTreeSet::new();

    while i < len {
        let b = bytes[i];
        if b == b'\n' {
            line += 1;
            i += 1;
            continue;
        }
        if matches!(b, b'r' | b'b' | b'c')
            && let Some((hashes, body_start)) = raw_string_hashes(bytes, i)
        {
            i = body_start;
            while i < len {
                if bytes[i] == b'\n' {
                    line += 1;
                    i += 1;
                    continue;
                }
                if bytes[i] == b'"'
                    && i + hashes < len
                    && bytes[i + 1..=i + hashes].iter().all(|&c| c == b'#')
                {
                    i += 1 + hashes;
                    break;
                }
                i += 1;
            }
            continue;
        }
        if b == b'"' {
            i += 1;
            while i < len {
                if bytes[i] == b'\\' {
                    if i + 1 < len && bytes[i + 1] == b'\n' {
                        line += 1;
                    } else if i + 2 < len && bytes[i + 1] == b'\r' && bytes[i + 2] == b'\n' {
                        line += 1;
                        i += 3;
                        continue;
                    }
                    i = (i + 2).min(len);
                    continue;
                }
                if bytes[i] == b'\n' {
                    line += 1;
                }
                if bytes[i] == b'"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }
        if b == b'\''
            && let Some(next) = skip_char_literal(source, i)
        {
            i = next;
            continue;
        }
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            if !is_exempt_safety_comment(&source_lines, line) {
                lines.insert(line);
            }
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            lines.insert(line);
            i += 2;
            let mut depth = 1usize;
            while i < len && depth > 0 {
                if bytes[i] == b'\n' {
                    line += 1;
                    lines.insert(line);
                    i += 1;
                } else if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if i + 1 < len && bytes[i] == b'*' && bytes[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            continue;
        }
        i += 1;
    }

    lines
}

fn collect_rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("failed to read directory {}: {e}", dir.display()));
    let mut children = Vec::new();
    for entry in entries {
        let entry = entry.unwrap_or_else(|e| {
            panic!("failed to read entry in {}: {e}", dir.display());
        });
        let file_type = entry.file_type().unwrap_or_else(|e| {
            panic!("failed to inspect {}: {e}", entry.path().display());
        });
        children.push((entry.path(), file_type));
    }
    children.sort_by(|a, b| a.0.cmp(&b.0));
    for (path, file_type) in children {
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            collect_rust_files(&path, out);
        } else if file_type.is_file() && path.extension().and_then(|s| s.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

fn relative_key(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .expect("file under repo root")
        .to_string_lossy()
        .replace('\\', "/")
}

fn scan_repo_comments(root: &Path) -> BTreeMap<String, BTreeSet<usize>> {
    let mut files = Vec::new();
    for required in ["src", "tests"] {
        collect_rust_files(&root.join(required), &mut files);
    }
    let examples = root.join("examples");
    if examples.exists() {
        collect_rust_files(&examples, &mut files);
    }
    let build_rs = root.join("build.rs");
    if build_rs.is_file() {
        files.push(build_rs);
    }
    files.sort();

    let mut counts = BTreeMap::new();
    for path in files {
        let source = fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
        let lines = commented_lines(&source);
        if !lines.is_empty() {
            counts.insert(relative_key(root, &path), lines);
        }
    }
    counts
}

fn evaluate_ratchet(
    actual: &BTreeMap<String, BTreeSet<usize>>,
    baseline: &BTreeMap<String, usize>,
) -> RatchetReport {
    let mut report = RatchetReport::default();

    for (file, lines) in actual {
        let allowed = baseline.get(file).copied().unwrap_or(0);
        if lines.len() > allowed {
            let line_list = lines
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            report.violations.push(format!(
                "{file}: {} comment line(s) found (lines {line_list}), ratchet allows {allowed}",
                lines.len()
            ));
        }
    }

    for (file, &allowed) in baseline {
        let count = actual.get(file).map_or(0, BTreeSet::len);
        if allowed == 0 || count < allowed {
            report.tightenable.push(format!(
                "{file}: ratchet allows {allowed}, but only {count} comment line(s) remain"
            ));
        }
    }

    report
}

fn verify_ratchet_did_not_increase(
    base: &BTreeMap<String, usize>,
    head: &BTreeMap<String, usize>,
) -> Vec<String> {
    let mut increases = Vec::new();
    for (file, &head_allowed) in head {
        let base_allowed = base.get(file).copied().unwrap_or(0);
        if head_allowed > base_allowed {
            increases.push(format!(
                "{file}: .comment-ratchet.json increased from {base_allowed} to {head_allowed}"
            ));
        }
    }
    increases
}

fn tightened_ratchet(actual: &BTreeMap<String, BTreeSet<usize>>) -> CommentRatchet {
    let files = actual
        .iter()
        .filter(|(_, lines)| !lines.is_empty())
        .map(|(file, lines)| (file.clone(), lines.len()))
        .collect();
    CommentRatchet { files }
}

fn read_ratchet(path: &Path) -> CommentRatchet {
    let raw =
        fs::read_to_string(path).unwrap_or_else(|e| panic!("missing {}: {e}", path.display()));
    serde_json::from_str(&raw).unwrap_or_else(|e| panic!("invalid {}: {e}", path.display()))
}

#[test]
fn rust_sources_obey_comment_ratchet() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let ratchet_path = root.join(".comment-ratchet.json");
    let ratchet = read_ratchet(&ratchet_path);

    if let Some(base_path) = std::env::var_os("COMMENT_RATCHET_BASE_JSON") {
        let base = read_ratchet(Path::new(&base_path));
        let increases = verify_ratchet_did_not_increase(&base.files, &ratchet.files);
        assert!(
            increases.is_empty(),
            ".comment-ratchet.json must only tighten relative to the base branch:\n  - {}",
            increases.join("\n  - ")
        );
    }

    let actual = scan_repo_comments(root);

    if std::env::var_os("LIST_COMMENTS").is_some() {
        for (file, lines) in &actual {
            let line_list = lines
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            println!("{file}: {} line(s) [{line_list}]", lines.len());
        }
    }

    let report = evaluate_ratchet(&actual, &ratchet.files);

    assert!(
        report.violations.is_empty(),
        "Rust code comments are banned by the comment ratchet (.comment-ratchet.json).\n\
         Remove these comments (or run /delete-comment to move decisions to docs/adr/ and file issues for hacks):\n  - {}",
        report.violations.join("\n  - ")
    );

    if !report.tightenable.is_empty() {
        if std::env::var_os("UPDATE_COMMENT_RATCHET").is_some() {
            let updated = tightened_ratchet(&actual);
            let mut serialized = serde_json::to_string_pretty(&updated).expect("serialize ratchet");
            serialized.push('\n');
            fs::write(&ratchet_path, serialized).expect("write tightened ratchet");
        } else {
            panic!(
                "Comment count dropped below .comment-ratchet.json! Tighten the ratchet with:\n\
                 UPDATE_COMMENT_RATCHET=1 cargo test --test no_comments\n  - {}",
                report.tightenable.join("\n  - ")
            );
        }
    }
}

#[test]
fn lexer_handles_strings_raw_strings_chars_lifetimes_shebangs_and_nested_comments() {
    let sample = concat!(
        "#!/usr//bin/env rust-script\r\n",
        "fn f<'a>(s: &'a str) {\r\n",
        "    let a = \"// not a comment /* nope */\";\r\n",
        "    let b = r#\"// also not /* a comment */\"#;\r\n",
        "    let c = br\"// byte raw\";\r\n",
        "    let d = cr#\"// c raw /* nope */\"#;\r\n",
        "    let e = c\"// c string\";\r\n",
        "    let f = \"multiline \\\r\n// still inside string\";\r\n",
        "    let g = '/';\r\n",
        "    let h = b'/';\r\n",
        "    let i = '\\'';\r\n",
        "    let err = 1;\r\n",
        "    let _ = (s, a, b, c, d, e, f, g, h, i, err);\r\n",
        "}\r\n"
    );
    assert!(commented_lines(sample).is_empty());

    let inner_attr = "#![allow(dead_code)] // flagged\nfn main() {}\n";
    assert_eq!(commented_lines(inner_attr), BTreeSet::from([1]));

    let with_comments = concat!(
        "fn g() {\n",
        "    // line comment\n",
        "    let x = 1; /// doc comment\n",
        "    /* outer\n",
        "       /* inner */\n",
        "       end */\n",
        "    let _ = x;\n",
        "}\n"
    );
    assert_eq!(
        commented_lines(with_comments),
        BTreeSet::from([2, 3, 4, 5, 6])
    );
}

#[test]
fn safety_comments_are_only_exempt_when_justifying_unsafe() {
    let valid = concat!(
        "fn ok(p: *const u8) -> u8 {\n",
        "    // SAFETY: p is valid and aligned.\n",
        "    unsafe { *p }\n",
        "}\n"
    );
    assert!(commented_lines(valid).is_empty());

    let abused = concat!(
        "fn bad() {\n",
        "    // SAFETY: not actually unsafe\n",
        "    let x = 1;\n",
        "    // SAFETY:\n",
        "    unsafe { let _ = x; }\n",
        "    let y = 2; // SAFETY: inline\n",
        "    unsafe { let _ = y; }\n",
        "}\n"
    );
    assert_eq!(commented_lines(abused), BTreeSet::from([2, 4, 6]));
}

#[test]
fn ratchet_blocks_increases_requires_tightening_and_rejects_base_bumps() {
    let mut baseline = BTreeMap::new();
    baseline.insert("src/a.rs".to_string(), 2);

    let mut increased = BTreeMap::new();
    increased.insert("src/a.rs".to_string(), BTreeSet::from([1, 2, 3]));
    increased.insert("src/new.rs".to_string(), BTreeSet::from([5]));
    let report = evaluate_ratchet(&increased, &baseline);
    assert_eq!(report.violations.len(), 2);
    assert!(report.tightenable.is_empty());

    let mut decreased = BTreeMap::new();
    decreased.insert("src/a.rs".to_string(), BTreeSet::from([1]));
    let report = evaluate_ratchet(&decreased, &baseline);
    assert!(report.violations.is_empty());
    assert_eq!(report.tightenable.len(), 1);
    assert_eq!(
        tightened_ratchet(&decreased).files,
        BTreeMap::from([("src/a.rs".to_string(), 1)])
    );

    let bumped_head = BTreeMap::from([("src/a.rs".to_string(), 3), ("src/b.rs".to_string(), 1)]);
    assert_eq!(
        verify_ratchet_did_not_increase(&baseline, &bumped_head).len(),
        2
    );
    let tightened_head = BTreeMap::from([("src/a.rs".to_string(), 1)]);
    assert!(verify_ratchet_did_not_increase(&baseline, &tightened_head).is_empty());
}
