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

function prepareNpxInstall() {
  const target = path.join(stableInstallDir(), exeName);
  if (!hasFlag("--dry-run")) {
    fs.mkdirSync(path.dirname(target), { recursive: true });
    const tmp = `${target}.npx-${process.pid}`;
    fs.copyFileSync(binPath, tmp);
    fs.chmodSync(tmp, 0o755);
    fs.renameSync(tmp, target);
    console.error(`omniline: copied the binary to ${target} (npx cache is temporary)`);
  }
  return ["--binary", target];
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
if (command === "install" && runningFromNpxCache() && !hasFlag("--binary")) {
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
