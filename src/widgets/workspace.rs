//! Widgets fed by the local workspace: Git branch, diff, repo, worktree, and cwd.

use super::*;

pub(super) fn render_git_branch(
    workspace: &WorkspaceInfo,
    config: &Config,
    icons: &Icons,
) -> Option<RenderedSegment> {
    let cfg = &config.widgets.git_branch;
    if cfg.disabled {
        return None;
    }
    let git = workspace.git.as_ref()?;
    let branch = git.branch.as_deref().filter(|b| !b.is_empty())?;
    let color = resolve_color(cfg.color.as_deref(), ColorToken::Magenta);
    let mut spans = vec![StyledSpan::colored(
        format!("{} {branch}", icons.branch),
        color,
    )];
    if git.ahead > 0 {
        spans.push(StyledSpan::colored(
            format!(" ↑{}", git.ahead),
            ColorToken::Green,
        ));
    }
    if git.behind > 0 {
        spans.push(StyledSpan::colored(
            format!(" ↓{}", git.behind),
            ColorToken::Red,
        ));
    }
    let compact_spans = Some(vec![StyledSpan::colored(
        format!("{} {branch}", icons.branch),
        color,
    )]);
    Some(RenderedSegment {
        spans,
        compact_spans,
        priority: 80,
    })
}

pub(super) fn render_git_diff(
    workspace: &WorkspaceInfo,
    config: &Config,
) -> Option<RenderedSegment> {
    let cfg = &config.widgets.git_diff;
    if cfg.disabled {
        return None;
    }
    let git = workspace.git.as_ref()?;
    let color = resolve_color(cfg.color.as_deref(), ColorToken::Yellow);
    if git.insertions > 0 || git.deletions > 0 {
        Some(RenderedSegment::single(
            format!("(+{},-{})", git.insertions, git.deletions),
            color,
            60,
        ))
    } else if git.untracked > 0 {
        Some(RenderedSegment::single(
            format!("?{}", git.untracked),
            color,
            60,
        ))
    } else if git.dirty {
        Some(RenderedSegment::single("*", color, 60))
    } else {
        None
    }
}

pub(super) fn render_repo(workspace: &WorkspaceInfo, config: &Config) -> Option<RenderedSegment> {
    let cfg = &config.widgets.repo;
    if cfg.disabled {
        return None;
    }
    let git = workspace.git.as_ref()?;
    let color = resolve_color(cfg.color.as_deref(), ColorToken::White);
    let mut spans = vec![StyledSpan::colored(git.repo_name.clone(), color)];
    let mut compact_spans = None;
    if let Some(wt) = git.worktree_name.as_deref().filter(|s| !s.is_empty()) {
        spans.push(StyledSpan::colored(" › ", ColorToken::Gray));
        spans.push(StyledSpan::colored(
            format!("worktree: {wt}"),
            ColorToken::Magenta,
        ));
        compact_spans = Some(vec![
            StyledSpan::colored(git.repo_name.clone(), color),
            StyledSpan::colored(format!(" › {wt}"), ColorToken::Magenta),
        ]);
    }
    Some(RenderedSegment {
        spans,
        compact_spans,
        priority: 65,
    })
}

pub(super) fn render_worktree(
    workspace: &WorkspaceInfo,
    config: &Config,
) -> Option<RenderedSegment> {
    let cfg = &config.widgets.worktree;
    if cfg.disabled {
        return None;
    }
    let git = workspace.git.as_ref()?;
    let wt = git.worktree_name.as_deref().filter(|s| !s.is_empty())?;
    let color = resolve_color(cfg.color.as_deref(), ColorToken::Magenta);
    Some(RenderedSegment {
        spans: vec![StyledSpan::colored(format!("worktree: {wt}"), color)],
        compact_spans: Some(vec![StyledSpan::colored(wt.to_string(), color)]),
        priority: 30,
    })
}

pub(super) fn render_cwd(workspace: &WorkspaceInfo, config: &Config) -> Option<RenderedSegment> {
    let cfg = &config.widgets.cwd;
    if cfg.disabled {
        return None;
    }
    let cwd = workspace.cwd.as_deref()?;
    let formatted = format_cwd(cwd, workspace.home_dir.as_deref(), cfg.fish_style);
    if formatted.is_empty() {
        return None;
    }
    let color = resolve_color(cfg.color.as_deref(), ColorToken::Cyan);
    let compact = cwd
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|s| !s.is_empty())
        .map(|base| vec![StyledSpan::colored(base.to_string(), color)]);
    Some(RenderedSegment {
        spans: vec![StyledSpan::colored(formatted, color)],
        compact_spans: compact,
        priority: 65,
    })
}

fn format_cwd(cwd: &Path, home: Option<&Path>, fish_style: bool) -> String {
    if let Some(h) = home
        && let Ok(stripped) = cwd.strip_prefix(h)
    {
        let parts = collect_normal_components(stripped);
        if parts.is_empty() {
            return "~".to_string();
        }
        return format!("~/{}", join_path_parts(&parts, fish_style));
    }

    let mut prefix = String::new();
    let mut has_root = false;
    let mut parts = Vec::new();
    for comp in cwd.components() {
        match comp {
            Component::Prefix(p) => {
                prefix.push_str(&p.as_os_str().to_string_lossy());
            }
            Component::RootDir => {
                has_root = true;
            }
            Component::Normal(seg) => {
                parts.push(seg.to_string_lossy().into_owned());
            }
            Component::CurDir => parts.push(".".to_string()),
            Component::ParentDir => parts.push("..".to_string()),
        }
    }

    let root = if has_root {
        format!("{prefix}/")
    } else {
        prefix
    };

    if parts.is_empty() {
        return if root.is_empty() {
            cwd.display().to_string()
        } else {
            root
        };
    }

    format!("{root}{}", join_path_parts(&parts, fish_style))
}

fn collect_normal_components(path: &Path) -> Vec<String> {
    path.components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect()
}

fn join_path_parts(parts: &[String], fish_style: bool) -> String {
    let last_idx = parts.len().saturating_sub(1);
    parts
        .iter()
        .enumerate()
        .map(|(i, part)| {
            if !fish_style || i == last_idx || part == "." || part == ".." {
                part.clone()
            } else {
                shorten_segment(part)
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn shorten_segment(seg: &str) -> String {
    let mut chars = seg.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    if first == '.'
        && let Some(second) = chars.next()
    {
        format!(".{second}")
    } else {
        first.to_string()
    }
}
