#!/usr/bin/env node
"use strict";

const { spawnSync } = require("node:child_process");
const path = require("node:path");

const exeName = process.platform === "win32" ? "omniline.exe" : "omniline";
const binPath = path.join(__dirname, "..", "vendor", exeName);

const res = spawnSync(binPath, process.argv.slice(2), { stdio: "inherit" });
if (res.error) {
  console.error(
    `omniline: failed to launch native binary at ${binPath}: ${res.error.message}`
  );
  process.exit(1);
}
process.exit(res.status === null ? 1 : res.status);
