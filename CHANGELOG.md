# Changelog

## [0.9.2](https://github.com/abuhamza/omniline/compare/v0.9.1...v0.9.2) (2026-12-17)


### Bug Fixes

* **context:** align context bar fraction with host compaction percentage ([#81](https://github.com/abuhamza/omniline/issues/81)) ([aeee32d](https://github.com/abuhamza/omniline/commit/aeee32d2e4ddb1b278267d3cff7062834b0d970d))

## [0.9.1](https://github.com/abuhamza/omniline/compare/v0.9.0...v0.9.1) (2026-12-13)


### Bug Fixes

* **codex:** preserve rollout records starting at the tail-seek boundary ([#78](https://github.com/abuhamza/omniline/issues/78)) ([9b7bbfa](https://github.com/abuhamza/omniline/commit/9b7bbfadbebb7d85e68ec2945c75d2145bc4a843))
* **render:** truncate styled spans on extended grapheme clusters ([#76](https://github.com/abuhamza/omniline/issues/76)) ([386f80d](https://github.com/abuhamza/omniline/commit/386f80d902ce9cc4beea8aaff09ca4641ed19f72))
* **transcript:** scan JSON prefix tokens for session start timestamps ([#77](https://github.com/abuhamza/omniline/issues/77)) ([07b8f29](https://github.com/abuhamza/omniline/commit/07b8f29d166e1374210a387cc05d177f4577fd6e))

## [0.9.0](https://github.com/abuhamza/omniline/compare/v0.8.0...v0.9.0) (2026-12-12)


### Features

* **codex:** show pre-prompt statusline placeholders and live session clock ([#60](https://github.com/abuhamza/omniline/issues/60)) ([2c472a8](https://github.com/abuhamza/omniline/commit/2c472a85bde2c01da3e64023ab72081abe09a964))


### Bug Fixes

* **deps:** update yanked serde 1.0.229 to 1.0.230 ([#74](https://github.com/abuhamza/omniline/issues/74)) ([950e6c2](https://github.com/abuhamza/omniline/commit/950e6c20c6a5551252ab320b54cd68b9e48f1bfc))
* verify npm publication and update serde_json ([#59](https://github.com/abuhamza/omniline/issues/59)) ([94753fc](https://github.com/abuhamza/omniline/commit/94753fc9a4dd93495c1a2e6bba4cd76153034840))

## [0.8.0](https://github.com/abuhamza/omniline/compare/v0.7.0...v0.8.0) (2026-12-06)


### Features

* **widgets:** show the context window size before the first prompt ([#57](https://github.com/abuhamza/omniline/issues/57)) ([88b2176](https://github.com/abuhamza/omniline/commit/88b21763d76d2fb9961647dac9c3a43935276128))

## [0.7.0](https://github.com/abuhamza/omniline/compare/v0.6.0...v0.7.0) (2026-12-06)


### Features

* streamline Omniline setup and harden releases ([#55](https://github.com/abuhamza/omniline/issues/55)) ([07072e3](https://github.com/abuhamza/omniline/commit/07072e3f88a0d49a67daf8e536534a76321df99b))

## [0.6.0](https://github.com/abuhamza/omniline/compare/v0.5.0...v0.6.0) (2026-12-05)


### Features

* **install:** handle npm and npx installs natively ([#41](https://github.com/abuhamza/omniline/issues/41)) ([314a253](https://github.com/abuhamza/omniline/commit/314a253424c1b4cd0c1a41d7b4d5bb30691a5dbb))
* **npm:** publish the npm wrapper and automate it in releases ([#39](https://github.com/abuhamza/omniline/issues/39)) ([52c2f8e](https://github.com/abuhamza/omniline/commit/52c2f8e79c352885090cba6409860efc5fd50fac))


### Bug Fixes

* honest quota and Git markers, live doctor latency, smaller release binary ([#38](https://github.com/abuhamza/omniline/issues/38)) ([a0403f6](https://github.com/abuhamza/omniline/commit/a0403f621cf3500ff1db8638d930a7e635e87a71))

## [0.5.0](https://github.com/abuhamza/omniline/compare/v0.4.0...v0.5.0) (2026-12-04)


### Features

* add Cursor Agent statusline support ([#34](https://github.com/abuhamza/omniline/issues/34)) ([506ba64](https://github.com/abuhamza/omniline/commit/506ba6448dc5751dfba85ee9c692902d053cd461))

## [0.4.0](https://github.com/abuhamza/omniline/compare/v0.3.0...v0.4.0) (2026-12-04)


### Features

* add omniline update command and latest.json metadata ([#32](https://github.com/abuhamza/omniline/issues/32)) ([c270d88](https://github.com/abuhamza/omniline/commit/c270d88b5c86d43dc93d5480d9c1a9a150a1ea4a))

## [0.3.0](https://github.com/abuhamza/omniline/compare/v0.2.1...v0.3.0) (2026-12-04)


### Features

* improve statusline installation and Codex rendering ([#30](https://github.com/abuhamza/omniline/issues/30)) ([aea829f](https://github.com/abuhamza/omniline/commit/aea829ffa1e4b3c00d3da1004c58d2adf8e8bcf2))

## [0.2.1](https://github.com/abuhamza/omniline/compare/v0.2.0...v0.2.1) (2026-12-03)


### Bug Fixes

* keep Codex status line responsive during slow refreshes ([770ed08](https://github.com/abuhamza/omniline/commit/770ed088242a41ab56e2dfcab058f1f0b4872fd2))
* keep Codex status line responsive during slow refreshes ([b8ffd36](https://github.com/abuhamza/omniline/commit/b8ffd36af75075fbf5e84e2cba83c5b9994b1989))
* keep footer data scoped and clean up command trees ([881f58f](https://github.com/abuhamza/omniline/commit/881f58f6808c795c8e079c87570e8fea87ff596f))
* kill Unix process groups via libc and speed up Windows cleanup test ([#28](https://github.com/abuhamza/omniline/issues/28)) ([9150228](https://github.com/abuhamza/omniline/commit/91502280e82ba82b6488a48a75d6e14930f3c945))
* preserve partial footer data and cancel pending refreshes ([81296d6](https://github.com/abuhamza/omniline/commit/81296d6ac41588262f0834d116d4fb4d4f9b4d43))

## [0.2.0](https://github.com/abuhamza/omniline/compare/v0.1.0...v0.2.0) (2026-12-02)


### Features

* add a checksummed installer for prebuilt releases ([#15](https://github.com/abuhamza/omniline/issues/15)) ([abfd705](https://github.com/abuhamza/omniline/commit/abfd705981bb6b0f39fa8a0d0363bf01c1406a03))
* add Homebrew tap, GitHub Pages installers, and signed APT/RPM repos ([#17](https://github.com/abuhamza/omniline/issues/17)) ([4cc0ba4](https://github.com/abuhamza/omniline/commit/4cc0ba4e3ccb22d2027f03c66fd750da2a8423c2))

## 0.1.0 (2026-12-02)


### Features

* add built-in presets, init, preset apply, and multi-CLI preview ([#9](https://github.com/abuhamza/omniline/issues/9)) ([c38aed6](https://github.com/abuhamza/omniline/commit/c38aed6710edf8c104fe1b195073de38932aac09))
* add ccstatusline importer and sanitized payload capture ([#10](https://github.com/abuhamza/omniline/issues/10)) ([fcdaa3d](https://github.com/abuhamza/omniline/commit/fcdaa3d244b3405020727ce6f88f4eb12105c566))
* add Claude Code & Gemini CLI adapters, auto-detect, overrides, and cost/clock/cli widgets ([#5](https://github.com/abuhamza/omniline/issues/5)) ([d98f283](https://github.com/abuhamza/omniline/commit/d98f283267f41b953bca0d29ebd266ac4a0f8e72))
* add Codex CLI stdio MCP statusline provider ([#6](https://github.com/abuhamza/omniline/issues/6)) ([420c327](https://github.com/abuhamza/omniline/commit/420c327920770c21898b1512ea213ca2f3ee3726))
* add GitHub Actions CI, cross-platform release packaging, and README ([#13](https://github.com/abuhamza/omniline/issues/13)) ([ffb04f1](https://github.com/abuhamza/omniline/commit/ffb04f1780950e60644fb6032e2e151af3905c73))
* add interactive ratatui live-preview TUI configurator ([#12](https://github.com/abuhamza/omniline/issues/12)) ([0dd9b17](https://github.com/abuhamza/omniline/commit/0dd9b171d3fb4b9b3ced4801156f39d8a40b4dd6))
* add local git enrichment widgets and TTL file cache ([#4](https://github.com/abuhamza/omniline/issues/4)) ([42e3a4f](https://github.com/abuhamza/omniline/commit/42e3a4f136c90af6677f6ad90f9ce9c28868f107))
* add safe CLI installer, uninstaller, and doctor diagnostics ([#11](https://github.com/abuhamza/omniline/issues/11)) ([0dccfbd](https://github.com/abuhamza/omniline/commit/0dccfbd0ff6d8e78fc1182a67e6752bd175c6260))
* add Starship-style [custom.&lt;name&gt;] shell widgets with TTL cache ([#8](https://github.com/abuhamza/omniline/issues/8)) ([95fcfa0](https://github.com/abuhamza/omniline/commit/95fcfa0a4a08c72fe368680a4ef7e730130d8b5b))
* add unified quota widget with burn-rate pacing and warnings ([#3](https://github.com/abuhamza/omniline/issues/3)) ([26762c5](https://github.com/abuhamza/omniline/commit/26762c5060814a07b9a037489338ae7ea28dfe22))
* add visual engine with Powerline/Pills, 6 themes, Nerd Font fallback, and responsive width truncation ([#7](https://github.com/abuhamza/omniline/issues/7)) ([10d01e3](https://github.com/abuhamza/omniline/commit/10d01e3cb50d727a06bc975370418407b5cc90af))
* scaffold omniline crate and agy render tracer bullet ([#2](https://github.com/abuhamza/omniline/issues/2)) ([7e09767](https://github.com/abuhamza/omniline/commit/7e09767d37c5a3eed10fa674b105a093e5cc679c))


### Bug Fixes

* check draft visibility with the release publisher token ([45f46c7](https://github.com/abuhamza/omniline/commit/45f46c74951c8cc6836d4e8d31a773c37e9da1c0))
* prepare Omniline for its first public release ([8d84851](https://github.com/abuhamza/omniline/commit/8d84851dd7233c7e476a3b9201bc3332830acd4c))
* run packaging after a successful rehearsal setup ([48ba746](https://github.com/abuhamza/omniline/commit/48ba746e0399b2897afc713e559b4334d83f8450))
* silence unused private_mode warning on non-Unix targets ([1245fb9](https://github.com/abuhamza/omniline/commit/1245fb9d7d767370f5bdb806618a4f21e1ca7bab))
