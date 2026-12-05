---
name: Omniline
description: Matte broadcast master-control rack design system for Omniline's multi-CLI Rust statusline web surface.
colors:
  amber: "#F59E0B"
  amber-hover: "#FBBF24"
  tally-ok: "#10B981"
  tally-ok-ink: "#071A12"
  chassis: "#121417"
  well: "#0D1014"
  bay-standby: "#161A1F"
  bay: "#1B1F24"
  bay-active: "#1F242B"
  bezel: "#2C333C"
  bezel-strong: "#3B4451"
  ink-muted: "#9AA8BA"
  ink: "#E6EAF0"
  ink-bright: "#FFFFFF"
typography:
  display:
    fontFamily: "\"Barlow Condensed\", sans-serif"
    fontSize: "clamp(2.55rem, 4vw, 3.75rem)"
    fontWeight: 700
    lineHeight: 0.96
    letterSpacing: "-0.02em"
  headline:
    fontFamily: "\"Barlow Condensed\", sans-serif"
    fontSize: "clamp(1.85rem, 2.8vw, 2.45rem)"
    fontWeight: 700
    lineHeight: 1.04
    letterSpacing: "-0.015em"
  title:
    fontFamily: "\"Barlow Condensed\", sans-serif"
    fontSize: "1.45rem"
    fontWeight: 700
    lineHeight: 1.05
    letterSpacing: "0em"
  body:
    fontFamily: "\"Hanken Grotesk\", sans-serif"
    fontSize: "1rem"
    fontWeight: 400
    lineHeight: 1.55
    letterSpacing: "0em"
  label:
    fontFamily: "\"Hanken Grotesk\", sans-serif"
    fontSize: "0.88rem"
    fontWeight: 600
    lineHeight: 1.35
    letterSpacing: "0em"
  mono:
    fontFamily: "\"JetBrains Mono\", monospace"
    fontSize: "0.8rem"
    fontWeight: 400
    lineHeight: 1.65
    letterSpacing: "0em"
    fontFeature: "\"tnum\""
rounded:
  xs: "3px"
  sm: "4px"
  md: "8px"
spacing:
  xs: "6px"
  sm: "12px"
  md: "18px"
  lg: "28px"
  xl: "56px"
components:
  button-primary:
    backgroundColor: "{colors.amber}"
    textColor: "{colors.chassis}"
    typography: "{typography.label}"
    rounded: "{rounded.sm}"
    padding: "0 22px"
    height: "46px"
  button-primary-hover:
    backgroundColor: "{colors.amber-hover}"
    textColor: "{colors.chassis}"
  button-primary-copied:
    backgroundColor: "{colors.tally-ok}"
    textColor: "{colors.tally-ok-ink}"
  button-secondary:
    backgroundColor: "{colors.well}"
    textColor: "{colors.ink}"
    typography: "{typography.label}"
    rounded: "{rounded.sm}"
    padding: "9px 14px"
    height: "40px"
  button-secondary-hover:
    backgroundColor: "{colors.well}"
    textColor: "{colors.amber}"
  install-tab:
    backgroundColor: "{colors.well}"
    textColor: "{colors.ink-muted}"
    typography: "{typography.label}"
    rounded: "{rounded.sm}"
    padding: "7px 13px"
    height: "36px"
  install-tab-active:
    backgroundColor: "{colors.bay-active}"
    textColor: "{colors.ink-bright}"
  control-chip:
    backgroundColor: "{colors.well}"
    textColor: "{colors.ink-muted}"
    typography: "{typography.label}"
    rounded: "{rounded.sm}"
    padding: "5px 10px"
    height: "34px"
  control-chip-active:
    backgroundColor: "{colors.bay-active}"
    textColor: "{colors.ink-bright}"
  monitor-bay:
    backgroundColor: "{colors.bay-standby}"
    textColor: "{colors.ink}"
    rounded: "{rounded.md}"
    padding: "13px 14px"
  monitor-bay-active:
    backgroundColor: "{colors.bay-active}"
    textColor: "{colors.ink}"
  toml-token:
    backgroundColor: "{colors.well}"
    textColor: "{colors.amber-hover}"
    typography: "{typography.mono}"
    rounded: "{rounded.xs}"
    padding: "0 5px"
  toml-token-traced:
    backgroundColor: "{colors.amber}"
    textColor: "{colors.chassis}"
  rack-nav:
    backgroundColor: "{colors.chassis}"
    textColor: "{colors.ink-muted}"
    typography: "{typography.label}"
    padding: "16px 0 14px"
---

# Design System: Omniline

## Overview

**Creative North Star: "The Broadcast Master-Control Rack"**

Omniline's visual system treats the browser as a matte dark-anodized broadcast studio rack rather than a soft marketing canvas. Every surface is machined from low-chroma charcoal slate, separated by crisp `1px` structural bezels and recessed display wells so live terminal telemetry, `config.toml` tokens, and one-line install commands remain effortless to scan at high information density.

Color is rationed like hardware tally lights: amber marks the single active channel, traced widget, or primary copy action, while emerald confirms live on-air status, cryptographic verification, and successful clipboard feedback. Depth never relies on ambient drop shadows or frosted glass; instead, five calibrated dark luminance steps distinguish deep recessed code wells from standard rack bays and lifted active channels.

Self-hosted typography completes the instrument posture—condensed display headers anchor sections without vertical bloat, neutral grotesk prose keeps documentation crisp, and tabular monospace locks telemetry columns and command strings into steady alignment with zero external network requests.

**Key Characteristics:**
- Matte dark-anodized charcoal chassis with zero drop shadows and `1px` machined bezel dividers.
- Two-signal hardware color grammar: amber for active selection and primary actions, emerald for on-air status and verification.
- Five-step tonal surface ladder separating recessed code wells, chassis ground, standby bays, standard bays, and active bays.
- Self-hosted three-voice type system (`Barlow Condensed`, `Hanken Grotesk`, `JetBrains Mono`) with tabular numerals on all telemetry.
- Crisp mechanical corners (`3px`, `4px`, `8px`) with pill radii reserved exclusively for simulated terminal statusline output.

## Colors

A matte charcoal-slate neutral chassis punctuated by two hardware tally signals—amber for selection and action, emerald for live confirmation.

### Primary
- **Signal Amber** (`#F59E0B`): Primary action button fill (`Copy Command`), active monitor bay and selected tab/chip borders, traced `config.toml` and UMD segment fills, keyboard `:focus-visible` outlines, and range slider accent.
- **Lifted Amber** (`#FBBF24`): Hover state for primary amber buttons and default foreground tint for interactive `config.toml` tokens.

### Secondary
- **On-Air Tally Emerald** (`#10B981`): Brand status LED, active `ON AIR` pill fill, verification shield icon, install command well code, wiring command code in the protocol table, and primary/secondary button copied-confirmation state.
- **Deep Tally Ink** (`#071A12`): High-contrast dark ink set directly on On-Air Tally Emerald fills (`ON AIR` tally pill and copied primary button).

### Neutral
- **Recessed Display Well** (`#0D1014`): Deepest surface for UMD statusline screens, `config.toml` code blocks, install and setup command wells, workbench viewport, table header row, and idle control/tab fills.
- **Rack Chassis Ground** (`#121417`): Page ground, scrollbar track, and dark ink on Signal Amber fills (primary buttons, signal readout key, traced segments).
- **Standby Monitor Bay** (`#161A1F`): Slightly dimmed surface for unselected CLI monitor bays in the 2×2 multiviewer (paired with `#252B33` resting border).
- **Rack Bay Surface** (`#1B1F24`): Standard module container for the install bay, signal readout strip, `config.toml` panel, workbench frame, editor figure, setup panel, protocol table container, and version chip.
- **Active Bay Lift** (`#1F242B`): Elevated neutral fill for the currently selected monitor bay, active install channel tab, and pressed workbench control chip.
- **Machined Bezel** (`#2C333C`): Default `1px solid` structural border and horizontal section/header/footer divider.
- **Strong Bezel** (`#3B4451`): Emphasized `1px solid` border on the primary install bay, secondary buttons, hovered bays/tabs/chips, dashed terminal width frame, link underlines, and scrollbar thumb.
- **Cool Slate Ink** (`#9AA8BA`): Secondary prose, section subtitles, navigation links, table headers, channel labels, sample telemetry tags, and standby pill text.
- **Primary Rack Ink** (`#E6EAF0`): Default body copy, active descriptions, inline code, secondary button text, and table cell copy.
- **Peak White Ink** (`#FFFFFF`): Display `h1`/`h2`/`h3` headings, brand wordmark, selected tab/chip labels, and hovered navigation links.

### Named Rules
**The Two-Tally Rule.** Signal Amber (`#F59E0B`) owns user intent—active selection, keyboard focus, and primary CTAs—while On-Air Tally Emerald (`#10B981`) owns system truth—live status, verified commands, and copy confirmation. Never swap their meanings or introduce a third UI chrome accent.

**The Telemetry Isolation Rule.** Syntax and statusline segment colors (`#93C5FD`, `#FCD34D`, `#C4B5FD`, `#86EFAC`) and the six simulated terminal themes live strictly inside recessed Display Wells (`#0D1014`). Never leak terminal theme colors into outer rack chrome.

## Typography

**Display Font:** Barlow Condensed (fallback: `sans-serif`), self-hosted WOFF2 (`600`, `700`).
**Body Font:** Hanken Grotesk (fallback: `sans-serif`), self-hosted WOFF2 (`400`, `600`).
**Label/Mono Font:** JetBrains Mono (fallback: `monospace`), self-hosted WOFF2 (`400`, `600`).

**Character:** Tight, upright industrial display headlines pair with calm, readable neo-grotesk prose and tabular monospace telemetry, keeping technical density legible without crowding the viewport.

### Hierarchy
- **Display** (`700`, `clamp(2.55rem, 4vw, 3.75rem)`, `0.96` line-height, `-0.02em` tracking): Primary hero `h1` only, set in Peak White (`#FFFFFF`) with `text-wrap: balance`.
- **Headline** (`700`, `clamp(1.85rem, 2.8vw, 2.45rem)`, `1.04` line-height, `-0.015em` tracking): Major section `h2` headers paired with right-aligned or wrapped subtitles.
- **Title** (`700`, `1.45rem`, `1.05` line-height): Panel-level `h3` headings (e.g., setup panel). The top-bar brand wordmark extends this voice to `1.75rem`, `1` line-height, `0.04em` tracking, uppercase.
- **Body** (`400`, `1rem` / `16px`, `1.55` line-height): General technical copy and descriptions; lead and section subtitle prose caps at `56ch`–`62ch`.
- **Label** (`600`, `0.84rem`–`0.95rem`, `1.35` line-height): Navigation links (`0.94rem`), primary button (`0.95rem`), install tabs and secondary buttons (`0.88rem`), workbench control chips and labels (`0.84rem`), and table column headers.
- **Mono** (`400` / `600`, `0.68rem`–`0.9rem`, `1.55`–`1.8` line-height, `font-variant-numeric: tabular-nums`): Exclusively for live statusline segments (`0.78rem`), `config.toml` code (`0.8rem`), install commands (`0.9rem`), setup commands (`0.82rem`), channel bars (`0.72rem`), tally pills (`0.68rem`), version chip (`0.78rem`), and width column readouts (`0.82rem`).

### Named Rules
**The Tabular Telemetry Rule.** Every numeric counter, percentage, column width readout, version chip, and statusline screen must use `JetBrains Mono` with `font-variant-numeric: tabular-nums` so live state updates never jitter horizontally.

**The Self-Hosted Zero-Request Rule.** All WOFF2 font faces ship locally under `fonts/` with `font-display: swap`. Never link Google Fonts or external CDN stylesheets.

## Layout

The page sits inside a centered single-column rack chassis (`max-width: 1360px`) with `32px` horizontal padding on desktop, dropping to `16px` at `720px` and below. Above the fold, the console deck combines an asymmetric upper grid (`1.15fr` multiviewer column to `0.85fr` headline and `config.toml` column, `22px` gap) over a full-width install bay (`16px` vertical deck gap). Inside the left column, four CLI monitor bays form a `2×2` grid (`12px` gap) above an inline signal readout bar.

Below the fold, each major passage is separated by a `1px solid` Machined Bezel top rule with generous top-heavy rhythm (`56px` margin-top and `56px` padding-top on desktop; `40px` on mobile) and a compact `20px` gap below section headers so headings bind tightly to their content. The TUI editor section uses a `1.35fr 0.65fr` asymmetric split (`24px` gap) pairing the real terminal recording with the four-command setup panel. Section order below the fold: workbench, editor, maintenance patch bay (`#maintain`), protocol matrix.

Spacing follows a five-step scale: `6px` (`xs`), `12px` (`sm`), `18px` (`md`), `28px` (`lg`), and `56px` (`xl`). Two responsive breakpoints govern layout shifts:
- **Tablet (`max-width: 1120px`):** Stacks `.upper-deck` and `.editor-grid` to a single column, promotes the headline and `config.toml` column above the multiviewer (`order: -1`), and resets the workbench width slider's `margin-left: auto`.
- **Mobile (`max-width: 720px`):** Collapses the `2×2` multiviewer and install command row to single columns, expands the primary copy button to `100%` width, tightens panel padding (`14px`), and converts the per-CLI protocol `<table>` into stacked `data-label` blocks with hidden `<thead>`.

## Elevation & Depth

Omniline is strictly flat—there are **no `box-shadow` declarations** anywhere in the system. Spatial hierarchy is communicated exclusively through five dark-anodized tonal steps and `1px solid` machined borders:

1. **Recessed Well (`#0D1014`)** — deepest inset plane for code, telemetry screens, and idle buttons.
2. **Chassis Ground (`#121417`)** — primary page plane.
3. **Standby Bay (`#161A1F`)** — dimmed selectable monitor cards at rest.
4. **Rack Bay (`#1B1F24`)** — standard structural modules and panels.
5. **Active Bay (`#1F242B`)** — highest neutral plane for selected channels, tabs, and pressed controls, framed by a `1px solid` Signal Amber (`#F59E0B`) border.

Hover and focus transitions use a single crisp hardware easing curve (`cubic-bezier(0.16, 1, 0.3, 1)`) across `160ms`–`240ms`, and `@media (prefers-reduced-motion: reduce)` collapses all durations to `0.01ms` and disables smooth scrolling.

### Named Rules
**The Flat-Rack Rule.** Never apply drop shadows, ambient glows, or backdrop blur to lift a surface. Communicate depth by stepping one level up the dark tonal ladder and sharpening the `1px` bezel from `#2C333C` to `#3B4451` or `#F59E0B`.

## Shapes

Form language is mechanical and squared-off, echoing anodized rack faceplates:
- **Micro corners (`3px`, `rounded.xs`):** Tally pills, traced statusline segments, signal readout key badges, and interactive `config.toml` tokens.
- **Control corners (`4px`, `rounded.sm`):** Primary and secondary buttons, install channel tabs, workbench control chips, version chip, UMD display screens, command wells, and the dashed terminal simulation frame (`1px dashed #3B4451`).
- **Module corners (`8px`, `rounded.md`):** Monitor bays, signal readout strip, `config.toml` panel, install bay, workbench frame, editor figure, setup panel, and protocol table wrapper.
- **Hardware indicator (`2px`):** The `11px × 11px` emerald `.tally-led` square in the top rack header.
- **Full pill (`999px`):** Used only for the scrollbar thumb and simulated terminal `pills` style segments inside the workbench—never for chrome buttons or tabs.

### Named Rules
**The Machined-Corner Rule.** Keep chrome corners tight (`4px` controls nested inside `8px` bays). Reserve pill radii (`999px`) strictly for simulated terminal statusline output so chrome never visually collides with the statusline it frames.

## Components

Every component feels tactile, flat, and instrument-grade: crisp `1px` borders, clear hit targets (`34px`–`46px` minimum height), and unambiguous amber/emerald state shifts.

### Buttons
- **Shape:** Squared control corners (`4px` radius).
- **Primary (`Copy Command`):** Solid Signal Amber (`#F59E0B`) fill and border with Rack Chassis Ground (`#121417`) ink, `0 22px` padding, `46px` min-height, `600` Hanken Grotesk (`0.95rem`), inline `16px` SVG icon with `8px` gap.
- **Hover / Focus / Copied:** Hover lifts fill and border to Lifted Amber (`#FBBF24`) over `180ms`. `:focus-visible` draws a `2px solid #F59E0B` outline with `2px` offset. On copy confirmation, fill and border switch to On-Air Tally Emerald (`#10B981`) with Deep Tally Ink (`#071A12`) for `1600ms`.
- **Secondary (`Copy Setup Sequence`):** Recessed Display Well (`#0D1014`) fill, `1px solid` Strong Bezel (`#3B4451`) border, Primary Rack Ink (`#E6EAF0`), `9px 14px` padding, `40px` min-height. Hover shifts border and text to Signal Amber (`#F59E0B`); copied state shifts both to On-Air Tally Emerald (`#10B981`).

### Chips
- **Install Channel Tabs:** Recessed Well (`#0D1014`) background, Cool Slate Ink (`#9AA8BA`), `1px solid #2C333C` border, `4px` radius, `7px 13px` padding, `36px` min-height, full roving-tabindex keyboard support (`ArrowLeft`/`ArrowRight`/`Home`/`End`). Active (`aria-selected="true"`) shifts to Active Bay Lift (`#1F242B`), Peak White (`#FFFFFF`) text, and `1px solid #F59E0B` border.
- **Workbench Calibration Chips:** Same recessed grammar at tighter density (`5px 10px` padding, `34px` min-height, `0.84rem`). Pressed (`aria-pressed="true"`) lifts to `#1F242B` with `#F59E0B` border and `#FFFFFF` text.
- **Tally & Version Chips:** Monospace micro-badges (`3px`–`4px` radius). Standby tally pills sit on `#0D1014` with `#9AA8BA` text; active `ON AIR` pills flip to `#10B981` fill with `#071A12` text. The header version chip sits on `#1B1F24` with `#2C333C` border.

### Cards / Containers
- **Corner Style:** Module corners (`8px` radius) enclosing recessed `4px` inner wells.
- **Background:** Rack Bay Surface (`#1B1F24`) for static panels (`install-bay`, `toml-panel`, `bench-frame`, `editor-frame`, `setup-panel`, `table-wrap`, `signal-readout`); Standby Bay (`#161A1F`) lifting to Active Bay (`#1F242B`) for interactive monitor bays.
- **Shadow Strategy:** None (see Elevation & Depth).
- **Border:** `1px solid #2C333C` standard; `1px solid #3B4451` on the primary install bay; `1px solid #F59E0B` on active monitor bay.
- **Internal Padding:** `13px 14px` on monitor bays, `16px 20px` on the install bay, `18px`–`20px` on setup and workbench panels.

### Demo Recording
- The editor section's figure plays `images/demo.mp4` (re-recorded from `docs/demo.tape` with `vhs`) inside the standard `editor-frame`, with native `controls`, `muted`, `loop`, `playsinline`, `preload="metadata"`, and the `images/demo-poster.webp` editor frame as poster. A fixed `aspect-ratio: 1200 / 640` on a `#0D1014` well prevents layout shift.
- Playback starts only while at least 40% of the video is in view and never under `prefers-reduced-motion: reduce`; a viewer's own pause is respected for the rest of the visit.

### Patch Bay (Maintenance List)
- The `#maintain` section is a single `rack bay` (`#1B1F24`, `8px` corners) holding a `<dl>` of rows separated by `1px solid #2C333C` rules: a `Barlow Condensed` Title-voice label (`1.45rem`, Peak White), a recessed `#0D1014` command well in `JetBrains Mono` (`0.82rem`, On-Air Emerald, like the protocol table's wiring commands), and Cool Slate prose capped at `62ch`.
- Columns are `9rem | minmax(0, 25rem) | 1fr` on desktop, `9rem | 1fr` with prose under the command below `1120px`, and a single stacked column below `720px`. Rows top-align, with prose nudged `4px` to sit on the command's first text line.

### Inputs / Fields
- **Style:** Native range slider (`input[type="range"]`, `150px` width) styled with `accent-color: #F59E0B` paired with a tabular monospace column readout (`min-width: 70px`, right-aligned, `#F59E0B`).
- **Focus:** Inherits global `2px solid #F59E0B` `:focus-visible` ring with `2px` offset.

### Navigation
- **Style:** Single-row top broadcast rack header (`16px 0 14px` padding, `1px solid #2C333C` bottom border) pairing the left brand cluster (`11px` emerald LED square + uppercase `Barlow Condensed` wordmark + monospace version chip) with right-aligned `Hanken Grotesk` `600` (`0.94rem`) anchor links (`22px` gap).
- **States & Mobile:** Links rest in Cool Slate Ink (`#9AA8BA`) without underlines and brighten to Peak White (`#FFFFFF`) on hover. Below `720px`, the header wraps cleanly with tightened `12px` nav gaps and `0.84rem` link text.

### Signature Component: Multiviewer Monitor Bay & Traceable Config
- Four interactive `<button>` monitor bays (`CH 01`–`CH 04`) represent the natively wired feeds: Antigravity (`agy`), Claude Code, Codex CLI, and Cursor Agent. Each bay stacks a monospace channel/tally bar, a recessed `#0D1014` UMD screen with semantic telemetry segments, and a bottom wiring-command line.
- Gemini CLI sits below the `2×2` grid as a full-width `AUX IN` bay (`.monitor-bay.is-aux`, `grid-column: 1 / -1`) labelled `PIPE ONLY`, with its screen and piped `omniline render --cli gemini` line side by side on one row (stacked below `720px`). The aux position states the integration gap structurally instead of granting Gemini an equal native channel.
- Clicking a bay promotes it to `ON AIR` (`#1F242B` fill, `#F59E0B` border, `#10B981` tally pill) while dimming peers to `STANDBY`.
- Hovering, focusing, or clicking any `config.toml` widget token (`.toml-token`) or UMD segment highlights all matching `data-seg` elements across all four bays in solid Signal Amber (`#F59E0B`) with `#121417` ink and updates the `aria-live="polite"` inline signal readout strip beneath the grid.
- The readout never changes height while tracing: every widget description is rendered into one grid cell (hidden copies are `visibility: hidden` and `aria-hidden`), so the tallest sizes the strip at any width, and the key badge holds `11ch`. The copy buttons stack their idle and `Copied` labels the same way, and the workbench terminal frame always reserves two rows, so no hover, trace, copy, or feed switch moves surrounding layout.
- The editor recording uses install-tab styling for its five clips (sample demo plus real Claude Code, Codex, Antigravity, and Cursor Agent sessions). On mobile, the fifth tab spans both columns. The dedicated play/pause button sits above the video and leaves the statusline visible. Clips autoplay muted while visible, never under `prefers-reduced-motion`, and the caption stack shares one grid cell so switching keeps the frame height.

## Do's and Don'ts

### Do:
- **Do** preserve the five-step dark tonal surface ladder (`#0D1014` → `#121417` → `#161A1F` → `#1B1F24` → `#1F242B`) and `1px solid` bezels to convey depth without shadows.
- **Do** use Signal Amber (`#F59E0B`) strictly for active selection, traced segments, focus outlines, and primary actions, and On-Air Tally Emerald (`#10B981`) strictly for live status, verified commands, and copy confirmation.
- **Do** apply `JetBrains Mono` with `font-variant-numeric: tabular-nums` on every telemetry value, counter, version badge, and CLI command.
- **Do** self-host all fonts and assets locally inside the static artifact with zero external runtime network requests.
- **Do** represent per-CLI integration capabilities honestly (native `statusLine` hooks for Claude Code and Antigravity, experimental stdio MCP provider for Codex CLI, JSON stdin renderer for Gemini CLI).
- **Do** keep `prefers-reduced-motion: reduce` support and `2px solid #F59E0B` `:focus-visible` rings intact on every interactive control.

### Don't:
- **Don't** add drop shadows, ambient glows, or frosted-glass blur to rack bays, buttons, or panels.
- **Don't** apply pill radii (`999px`) to UI chrome buttons or tabs; reserve pill shapes for simulated terminal statusline output.
- **Don't** leak simulated terminal theme colors (Catppuccin, Tokyo Night, Nord, Dracula, Gruvbox, ANSI) outside recessed Display Wells (`#0D1014`).
- **Don't** load external CDNs, remote Google Fonts, or third-party icon fonts.
- **Don't** fabricate user counts, customer logos, testimonials, latency benchmarks, or stock Gemini CLI hook support.
