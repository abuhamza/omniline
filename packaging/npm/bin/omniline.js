#!/usr/bin/env node
"use strict";

// The native binary handles npm specifics itself: `install` from the npx
// cache copies it to a stable directory, and `update` prints the npm command.

const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");

const exeName = process.platform === "win32" ? "omniline.exe" : "omniline";
const pkgRoot = path.join(__dirname, "..");
const binPath = path.join(pkgRoot, "vendor", exeName);

// Package managers that skip lifecycle scripts (pnpm 10 defaults,
// --ignore-scripts, some bun setups) leave vendor/ empty: fetch it now.
if (!fs.existsSync(binPath)) {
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

const res = spawnSync(binPath, process.argv.slice(2), { stdio: "inherit" });
if (res.error) {
  console.error(
    `omniline: failed to launch native binary at ${binPath}: ${res.error.message}`
  );
  process.exit(1);
}
process.exit(res.status === null ? 1 : res.status);
