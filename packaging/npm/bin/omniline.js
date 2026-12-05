#!/usr/bin/env node
"use strict";

const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");

const exeName = process.platform === "win32" ? "omniline.exe" : "omniline";
const pkgRoot = path.join(__dirname, "..");
const binPath = path.join(pkgRoot, "vendor", exeName);
const args = process.argv.slice(2);

// Package managers that skip lifecycle scripts (pnpm 10 defaults,
// --ignore-scripts, some bun setups) leave vendor/ empty: fetch it now.
function ensureBinary() {
  if (fs.existsSync(binPath)) return;
  const res = spawnSync(
    process.execPath,
    [path.join(pkgRoot, "scripts", "postinstall.js")],
    { stdio: "inherit" }
  );
  if (res.status !== 0 || !fs.existsSync(binPath)) {
    console.error("omniline: unable to download the native binary");
    process.exit(1);
  }
}

// npx runs from a cache that npm may prune; a host config pointing there
// would break later.
function runningFromNpxCache() {
  return pkgRoot.split(path.sep).includes("_npx");
}

function stableInstallDir() {
  return process.env.OMNILINE_INSTALL_DIR || path.join(os.homedir(), ".local", "bin");
}

function hasFlag(name) {
  return args.some((a) => a === name || a.startsWith(`${name}=`));
}

function versionOf(exe) {
  const res = spawnSync(exe, ["--version"], { encoding: "utf8" });
  const m = res.status === 0 && /(\d+)\.(\d+)\.(\d+)/.exec(res.stdout || "");
  return m ? m.slice(1, 4).map(Number) : null;
}

function compareVersions(a, b) {
  for (let i = 0; i < 3; i++) {
    if (a[i] !== b[i]) return a[i] - b[i];
  }
  return 0;
}

// Windows refuses to overwrite a running executable (for example the Codex MCP
// server) but allows renaming it, so move the old binary aside first, as
// packaging/install.ps1 does.
function replaceBinary(target) {
  const dir = path.dirname(target);
  fs.mkdirSync(dir, { recursive: true });
  for (const f of fs.readdirSync(dir)) {
    if (f.startsWith(`${exeName}.`) && f.endsWith(".old")) {
      try {
        fs.unlinkSync(path.join(dir, f));
      } catch {}
    }
  }
  const unique = `${process.pid}-${Date.now()}`;
  const staged = path.join(dir, `.omniline-${unique}.tmp`);
  fs.copyFileSync(binPath, staged);
  fs.chmodSync(staged, 0o755);
  let backup = null;
  if (fs.existsSync(target)) {
    backup = `${target}.${unique}.old`;
    fs.renameSync(target, backup);
  }
  try {
    fs.renameSync(staged, target);
  } catch (err) {
    if (backup && !fs.existsSync(target)) fs.renameSync(backup, target);
    try {
      fs.unlinkSync(staged);
    } catch {}
    throw err;
  }
  if (backup) {
    try {
      fs.unlinkSync(backup);
    } catch {}
  }
}

function prepareNpxInstall() {
  const target = path.join(stableInstallDir(), exeName);
  const binding = ["--binary", target];
  if (hasFlag("--dry-run")) return binding;

  const ours = versionOf(binPath);
  const existing = fs.existsSync(target) ? versionOf(target) : null;
  if (existing && ours && compareVersions(existing, ours) >= 0) {
    if (compareVersions(existing, ours) > 0) {
      console.error(
        `omniline: keeping the newer omniline ${existing.join(".")} at ${target}`
      );
    }
    return binding;
  }
  replaceBinary(target);
  console.error(`omniline: copied the binary to ${target} (npx cache is temporary)`);
  return binding;
}

const command = args[0];

if (command === "update") {
  console.error(
    runningFromNpxCache()
      ? `Update the copy wired into your CLIs with:\n  ${path.join(stableInstallDir(), exeName)} update`
      : "omniline was installed with npm. Update with:\n  npm install -g omniline@latest"
  );
  process.exit(1);
}

ensureBinary();

let finalArgs = args;
if (
  command === "install" &&
  runningFromNpxCache() &&
  !hasFlag("--binary") &&
  !hasFlag("--help") &&
  !hasFlag("-h")
) {
  finalArgs = [...args, ...prepareNpxInstall()];
}

const res = spawnSync(binPath, finalArgs, { stdio: "inherit" });
if (res.error) {
  console.error(
    `omniline: failed to launch native binary at ${binPath}: ${res.error.message}`
  );
  process.exit(1);
}
process.exit(res.status === null ? 1 : res.status);
