---
name: delete-comment
description: Audit and eliminate code comments by deleting tautologies/stale notes, filing issues for excuses, moving decisions into ADRs, and tightening `.comment-ratchet.json`. Use when `/delete-comment` is invoked or `tests/no_comments.rs` fails.
---

# Delete Comment

Audit every code comment in the requested scope, dispose of each one according to its category, and tighten `.comment-ratchet.json`.

## Scope and Inventory

Choose the mode matching the request:

- **Violation cleanup** (fixing a failing lint): run `cargo test --test no_comments` and work on the reported files and lines.
- **Full audit** (requested path or whole repo, including comments still within budget):
  - Rust (`src/`, `tests/`, `examples/`, `build.rs`): run `LIST_COMMENTS=1 cargo test --test no_comments -- --nocapture` (PowerShell: `$env:LIST_COMMENTS="1"; cargo test --test no_comments -- --nocapture`) to list every commented file and exact line number from the canonical lexer.
  - Non-Rust scripts (`packaging/`, `tests/packaging/`): scan `.sh`, `.js`, `.ps1`, `.rb`, and embedded CSS/JS in `.html`, skipping file shebangs and functional marker strings emitted into user profiles.

## Categories and Actions

Read each comment together with its surrounding code before classifying:

| Category | Definition | Action |
| --- | --- | --- |
| **Tautology** | Repeats what is already visible from names, types, or control flow | Delete (if it carries non-obvious provenance like a fixture version or float boundary, fold that detail into a symbol name, assertion message, or ADR first) |
| **Stale** | References removed code, outdated behavior, or drifted mockups | Delete |
| **Excuse** | Allows a hacky implementation or brittle workaround to stay in place | File a GitHub issue first (follow `docs/agents/issue-tracker.md`, check open issues for duplicates, apply `needs-triage` per `docs/agents/triage-labels.md`), then delete |
| **Decision Record** | Captures a hard-to-reverse, non-obvious trade-off a reader would otherwise "fix" | Move into a numbered ADR under `docs/adr/` (follow `docs/agents/domain.md`; group related decisions into one concise ADR and reference covering tests), then delete |

## Preserved Exceptions

- **`unsafe` safety justifications**: keep concise standalone `// SAFETY: <preconditions>` comments directly above `unsafe` blocks (exempted by `tests/no_comments.rs` only when immediately followed by `unsafe`).
- **`clap` CLI help (`src/cli.rs`)**: convert `///` doc comments to `#[command(about = "...")]` and `#[arg(..., help = "...")]` rather than deleting help text; verify both `-h` and `--help` (and `generate_completions`) stay byte-identical.
- **Functional markers & shebangs**: keep `#!` shebangs and string-literal markers written into user files (e.g., `# Omniline Bash completion`).

## Steps

1. Run the inventory for the requested scope and inspect every comment in context.
2. Categorize each comment and apply its action (issues and ADRs written before deleting comments).
3. Format touched Rust files (verify `git diff` has no unrelated formatting churn) and tighten the ratchet:
   - POSIX: `UPDATE_COMMENT_RATCHET=1 cargo test --test no_comments`
   - PowerShell: `$env:UPDATE_COMMENT_RATCHET="1"; cargo test --test no_comments`
   Never raise counts in `.comment-ratchet.json` (CI enforces non-increase against the PR base branch).
4. Verify:
   ```bash
   cargo fmt --check
   cargo clippy --locked --all-targets -- -D warnings
   cargo test --locked --all-targets
   ```
5. Report every comment handled by category, links to filed issues and ADRs, remaining ratchet total, and net lines changed.
