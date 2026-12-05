# Gemini CLI hooks research

Stock Gemini CLI has no statusline command contract. The `/statusline` slash command is an alias for `/footer`, which picks from a fixed list of built-in footer items. Gemini CLI does have command hooks on lifecycle events. An `AfterAgent` hook can write a rendered line to a file for tmux or another status bar. It cannot put text in Gemini's own footer. Checked against the latest stable release, **v0.72.0** (December 2, 2026, commit `6b254d01e029c1e5bef86cd321f8abdd762e577f`). [Gemini CLI releases][releases]

## Hook contract

**Events.** The events are `SessionStart`, `SessionEnd`, `BeforeAgent`, `AfterAgent`, `BeforeModel`, `AfterModel`, `BeforeToolSelection`, `BeforeTool`, `AfterTool`, `PreCompress`, and `Notification`. [hooks/index.md][hooks-index]

**Configuration.**
- Hooks live under a top-level `hooks` object in `settings.json`. Precedence runs from project `.gemini/settings.json`, to user `~/.gemini/settings.json`, to system `/etc/gemini-cli/settings.json`, and then to extensions. Event arrays merge by concatenation.
- Each entry has the shape `{ matcher?, sequential?, hooks: [{ type: "command", command, name?, timeout?, description? }] }`. [hooks/reference.md][hooks-ref] · [settingsSchema.ts][schema]
- The user directory honors `GEMINI_CLI_HOME` before `os.homedir()`. [paths.ts][paths]
- Gemini parses settings with `strip-json-comments`, so a user's file may contain comments. [settings.ts][settings]

**Enable and trust.**
- `hooksConfig.enabled` defaults to `true`, and changing it requires a restart. `hooksConfig.disabled` lists hook names that are turned off. `hooksConfig.notifications` defaults to `true` and shows a visual indicator while hooks run. [settingsSchema.ts][schema]
- Project-level hooks load only in trusted folders. Gemini fingerprints them by `name:command` and warns when they change. User-level hooks skip this check. [hookRegistry.ts][registry] · [trustedHooks.ts][trusted]

**Execution.**
- The `command` string runs through the platform shell (PowerShell on Windows), with the session's cwd as the working directory. The environment is sanitized and adds `GEMINI_SESSION_ID`, `GEMINI_CWD`, `GEMINI_PROJECT_DIR`, and `GEMINI_PLANS_DIR`.
- The default timeout is 60,000 ms.
- Hooks run synchronously, so the agent loop waits for them. The exception is `SessionEnd`, which Gemini does not wait for. [hookRunner.ts][runner] · [hooks/reference.md][hooks-ref]

**Output.**
- Gemini parses `stdout.trim() || stderr.trim()`. When stdout is empty, stderr is parsed instead.
- Text that is not JSON becomes a `systemMessage`, which is shown to the user in the terminal.
- Exit code 2 blocks the action. On `AfterAgent`, a block rejects the response, and Gemini sends stderr to the model as a new prompt to retry. [hookRunner.ts][runner] · [hooks/reference.md][hooks-ref]

## Payload mapping

Every event receives `session_id`, `transcript_path`, `cwd`, `hook_event_name`, and `timestamp`. `AfterAgent` adds `prompt`, `prompt_response`, and `stop_hook_active`. Only `BeforeModel` and `AfterModel` carry model data, in `llm_request.model` and `llm_response.usageMetadata`. `AfterModel` fires on every streamed chunk. [types.ts][types] · [hookTranslator.ts][translator] · [hooks/reference.md][hooks-ref]

| What Omniline needs | Source on stock Gemini v0.72.0 |
| --- | --- |
| Session ID, cwd, transcript path | Hook stdin: `session_id`, `cwd`, `transcript_path` |
| Model | Not in the `AfterAgent` stdin. The transcript's `type: "gemini"` records carry `model`. |
| Token counts | Not in the `AfterAgent` stdin. The transcript's `tokens: { input, output, cached, thoughts?, tool?, total }` holds them, mapped from `usageMetadata`. [chatRecordingTypes.ts][rec-types] |
| Context window size or used % | **Absent.** Gemini sends neither. Omniline would need its own model-to-limit table and could treat the last `tokens.input` as occupancy. |
| Quota or rate limit | **Absent** from hooks and the transcript |
| Session timing | Hook `timestamp`, and transcript `startTime` |

The transcript is JSONL. Its first line holds session metadata, followed by one line per message and `{"$set": …}` update records. [chatRecordingService.ts][rec-svc] Omniline's Gemini adapter (`src/adapters/gemini.rs`) expects top-level `model` and `context_window` objects. Piping the hook's stdin to it unchanged would therefore render little more than the cwd, git, and timing widgets. A useful line needs a new Gemini transcript reader, because `src/enrich/transcript.rs` reads only start timestamps today.

## Where output can appear

- **File for tmux or a status bar: works.** The hook writes the rendered line to a per-session file, keyed by `GEMINI_SESSION_ID` so separate panes don't overwrite each other. tmux `status-right` reads that file. The line updates once per turn, not live.
- **Terminal title: no-go.** The hook's stdio is piped, so it never reaches the terminal. Gemini also writes the title itself, because `ui.dynamicWindowTitle` defaults to `true`. Writing to `/dev/tty` would compete with Gemini's Ink renderer. [settingsSchema.ts][schema]
- **Gemini's own UI: no.** `systemMessage` prints a transcript line every turn. It is not a footer.

## Native footer or statusline

**No custom-command footer exists in v0.72.0.**
- PR #19001 added `/footer` (alias `/statusline`) with `ui.footer.items`, which picks from fixed IDs: `workspace`, `git-branch`, `sandbox`, `model-name`, `context-used`, `quota`, `memory-usage`, `session-id`, `hostname`, `auth`, `code-changes`, and `token-count`. No item runs a command. [footerCommand.tsx][footer-cmd] · [footerItems.ts][footer-items] · [PR #19001][pr19001]
- Feature request #8191 (a customizable statusline) closed as completed when PR #19001 merged. [#8191][i8191]
- #20476 asked for extension-contributed footer segments. It is closed, but its implementation PR #20485 closed unmerged. The last maintainer comment says there are no plans to work on it. [#20476][i20476] · [PR #20485][pr20485]
- #27322 describes a `statusLine.command` setting. No such key exists in the v0.42.0 or v0.72.0 settings schema, and the issue was closed as not planned. [#27322][i27322]
- No open issue or PR requesting a command-driven footer turned up in searches for "statusline", "status line", "footer", and "customFooter".

## Install and uninstall

`omniline install --cli gemini` would add the following to the user-scope `~/.gemini/settings.json`:

```json
{ "hooks": { "AfterAgent": [ { "hooks": [ {
  "name": "omniline", "type": "command", "timeout": 2000,
  "command": "'/path/to/omniline' render --cli gemini > \"${XDG_RUNTIME_DIR:-/tmp}/omniline-gemini-${GEMINI_SESSION_ID}\" 2>/dev/null; exit 0"
} ] } ] } }
```

The command needs these details:
- It ends with `exit 0`, so a non-zero exit can never trigger a retry. Exit code 2 from a failed argument parse would otherwise send stderr to the model as a new prompt.
- It sends stdout to the file and discards stderr, so nothing leaks into Gemini's UI.
- It sets a short `timeout`, because the hook blocks the end of every turn.
- It names the hook, so `/hooks disable omniline` works.
- A PowerShell variant is needed on Windows.

Backup and `--restore-backup` work as they do for the other CLIs (`create_backup` and `find_latest_backup` in `src/install/backup.rs`). Three parts are new:
1. **Patching.** Today's code replaces the `statusLine` key. Here it must append to `hooks.AfterAgent` and leave the user's other hooks alone.
2. **Uninstall.** `unpatch_json_settings` (`src/install/json_settings.rs`) removes only `statusLine` today. It must instead remove only the entry named `omniline` whose command passes `is_owned_statusline_command`, then prune empty arrays.
3. **Config handling.** `host_config_path` should honor `GEMINI_CLI_HOME`. `serde_json` cannot parse a settings file that contains comments, so install must refuse those files clearly.

## Recommendation

- **(a) Hook that writes a file for tmux or a terminal status bar: go with caveats.** It is technically clean at user scope. It depends on a new Gemini transcript reader for model and tokens. Context % needs Omniline's own limit table, and quota is unavailable. Updates arrive once per turn. Gemini shows a hook indicator unless the user disables `hooksConfig.notifications` (Omniline should not change that global setting). Document it as "hook-fed file for tmux", not as a Gemini statusline.
- **(b) Inside Gemini's UI: no-go** on v0.72.0. The footer accepts only built-in items, and there is no extension or command API for it. Keep `GEMINI_MANUAL` accurate.

## Verification

I read the v0.72.0 docs and source through the GitHub API, and the issues and PRs through `gh`. I did not run Gemini CLI. These points remain unverified:
- The hook indicator's appearance.
- That `${GEMINI_SESSION_ID}` expands correctly inside the redirect. With braces, the runner's text substitution skips it and the shell expands the environment variable instead. The braceless `$GEMINI_SESSION_ID` is pre-substituted in shell-quoted form.
- How quickly the transcript is flushed relative to `AfterAgent`. `appendFileSync` suggests it is written synchronously.
- Behavior on Windows.

## Sources

[releases]: https://github.com/google-gemini/gemini-cli/releases/tag/v0.72.0
[hooks-index]: https://github.com/google-gemini/gemini-cli/blob/v0.72.0/docs/hooks/index.md
[hooks-ref]: https://github.com/google-gemini/gemini-cli/blob/v0.72.0/docs/hooks/reference.md
[schema]: https://github.com/google-gemini/gemini-cli/blob/v0.72.0/packages/cli/src/config/settingsSchema.ts
[settings]: https://github.com/google-gemini/gemini-cli/blob/v0.72.0/packages/cli/src/config/settings.ts
[paths]: https://github.com/google-gemini/gemini-cli/blob/v0.72.0/packages/core/src/utils/paths.ts
[registry]: https://github.com/google-gemini/gemini-cli/blob/v0.72.0/packages/core/src/hooks/hookRegistry.ts
[trusted]: https://github.com/google-gemini/gemini-cli/blob/v0.72.0/packages/core/src/hooks/trustedHooks.ts
[runner]: https://github.com/google-gemini/gemini-cli/blob/v0.72.0/packages/core/src/hooks/hookRunner.ts
[types]: https://github.com/google-gemini/gemini-cli/blob/v0.72.0/packages/core/src/hooks/types.ts
[translator]: https://github.com/google-gemini/gemini-cli/blob/v0.72.0/packages/core/src/hooks/hookTranslator.ts
[rec-types]: https://github.com/google-gemini/gemini-cli/blob/v0.72.0/packages/core/src/services/chatRecordingTypes.ts
[rec-svc]: https://github.com/google-gemini/gemini-cli/blob/v0.72.0/packages/core/src/services/chatRecordingService.ts
[footer-cmd]: https://github.com/google-gemini/gemini-cli/blob/v0.72.0/packages/cli/src/ui/commands/footerCommand.tsx
[footer-items]: https://github.com/google-gemini/gemini-cli/blob/v0.72.0/packages/cli/src/config/footerItems.ts
[pr19001]: https://github.com/google-gemini/gemini-cli/pull/19001
[pr20485]: https://github.com/google-gemini/gemini-cli/pull/20485
[i8191]: https://github.com/google-gemini/gemini-cli/issues/8191
[i20476]: https://github.com/google-gemini/gemini-cli/issues/20476
[i27322]: https://github.com/google-gemini/gemini-cli/issues/27322

- Gemini CLI v0.72.0: [release][releases], [hooks overview][hooks-index], [hooks reference][hooks-ref]
- Source at v0.72.0: [settingsSchema.ts][schema], [hookRunner.ts][runner], [types.ts][types], [hookRegistry.ts][registry], [chatRecordingTypes.ts][rec-types], [footerCommand.tsx][footer-cmd], [footerItems.ts][footer-items]
- Issues and PRs: [#8191][i8191], [#19001][pr19001], [#20476][i20476], [#20485][pr20485], [#27322][i27322]
