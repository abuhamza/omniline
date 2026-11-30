#!/usr/bin/env node
"use strict";

const crypto = require("node:crypto");
const { execFileSync } = require("node:child_process");
const fs = require("node:fs");
const https = require("node:https");
const path = require("node:path");

const pkg = require("../package.json");
const repo = process.env.OMNILINE_REPO || "abuhamza/omniline";
const tag = `v${pkg.version}`;

function resolveTarget() {
  const { platform, arch } = process;
  if (platform === "linux" && arch === "x64") {
    return { target: "x86_64-unknown-linux-musl", ext: "tar.gz" };
  }
  if (platform === "linux" && arch === "arm64") {
    const isMusl = fs
      .readdirSync("/lib")
      .some((f) => f.startsWith("ld-musl-"));
    if (isMusl) {
      throw new Error(
        `Prebuilt ARM64 Linux binaries target glibc; on musl/Alpine ARM64 install from source via 'cargo install --git https://github.com/${repo}'`
      );
    }
    return { target: "aarch64-unknown-linux-gnu", ext: "tar.gz" };
  }
  if (platform === "darwin" && arch === "x64") {
    return { target: "x86_64-apple-darwin", ext: "tar.gz" };
  }
  if (platform === "darwin" && arch === "arm64") {
    return { target: "aarch64-apple-darwin", ext: "tar.gz" };
  }
  if (platform === "win32" && arch === "x64") {
    return { target: "x86_64-pc-windows-msvc", ext: "zip" };
  }
  throw new Error(`Unsupported platform ${platform}/${arch}`);
}

function download(url, destPath) {
  return new Promise((resolve, reject) => {
    https
      .get(url, (res) => {
        if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
          res.resume();
          return resolve(download(res.headers.location, destPath));
        }
        if (res.statusCode !== 200) {
          res.resume();
          return reject(new Error(`HTTP ${res.statusCode} downloading ${url}`));
        }
        const out = fs.createWriteStream(destPath);
        res.pipe(out);
        out.on("finish", () => out.close(resolve));
        out.on("error", reject);
      })
      .on("error", reject);
  });
}

async function main() {
  const { target, ext } = resolveTarget();
  const archive = `omniline-${tag}-${target}.${ext}`;
  const baseUrl = `https://github.com/${repo}/releases/download/${tag}`;
  const vendorDir = path.join(__dirname, "..", "vendor");
  fs.mkdirSync(vendorDir, { recursive: true });

  const archivePath = path.join(vendorDir, archive);
  const sumsPath = path.join(vendorDir, "SHA256SUMS.txt");

  await download(`${baseUrl}/${archive}`, archivePath);
  await download(`${baseUrl}/SHA256SUMS.txt`, sumsPath);

  const sums = fs.readFileSync(sumsPath, "utf8");
  const expectedLine = sums
    .split(/\r?\n/)
    .find((line) => line.trim().endsWith(` ${archive}`));
  if (!expectedLine) {
    throw new Error(`Missing SHA-256 entry for ${archive}`);
  }
  const expectedHash = expectedLine.trim().split(/\s+/)[0];
  const actualHash = crypto
    .createHash("sha256")
    .update(fs.readFileSync(archivePath))
    .digest("hex");
  if (expectedHash !== actualHash) {
    throw new Error(`SHA-256 mismatch for ${archive}`);
  }

  if (ext === "tar.gz") {
    execFileSync("tar", ["-xzf", archivePath, "-C", vendorDir]);
    fs.chmodSync(path.join(vendorDir, "omniline"), 0o755);
  } else {
    execFileSync(
      "powershell",
      [
        "-NoProfile",
        "-Command",
        "Expand-Archive -Force -LiteralPath $env:OMNILINE_ARCHIVE -DestinationPath $env:OMNILINE_VENDOR",
      ],
      {
        env: {
          ...process.env,
          OMNILINE_ARCHIVE: archivePath,
          OMNILINE_VENDOR: vendorDir,
        },
      }
    );
  }
  fs.unlinkSync(archivePath);
  fs.unlinkSync(sumsPath);
}

main().catch((err) => {
  console.error(`omniline postinstall failed: ${err.message}`);
  process.exit(1);
});
