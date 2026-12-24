// Membuat daftar checksum SHA-256 untuk artefak installer hasil `tauri build`.
// Pemakaian: node scripts/generate-checksums.mjs <direktori-bundle> <keluaran>
import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { readdir, stat, writeFile } from "node:fs/promises";
import path from "node:path";

const ARTIFACT_SUFFIXES = [
  ".msi",
  ".exe",
  ".dmg",
  ".pkg",
  ".deb",
  ".rpm",
  ".appimage",
  ".tar.gz",
];

const [bundleArg = "src-tauri/target/release/bundle", outputArg = "SHA256SUMS.txt"] =
  process.argv.slice(2);
const bundleDir = path.resolve(bundleArg);
const outputPath = path.resolve(outputArg);

async function walk(current, files) {
  const entries = await readdir(current, { withFileTypes: true });
  for (const entry of entries) {
    const full = path.join(current, entry.name);
    if (entry.isDirectory()) {
      await walk(full, files);
    } else if (entry.isFile()) {
      files.push(full);
    }
  }
}

function isArtifact(file) {
  const lower = file.toLowerCase();
  return ARTIFACT_SUFFIXES.some((suffix) => lower.endsWith(suffix));
}

function sha256(file) {
  return new Promise((resolve, reject) => {
    const hash = createHash("sha256");
    const stream = createReadStream(file);
    stream.on("data", (chunk) => hash.update(chunk));
    stream.on("end", () => resolve(hash.digest("hex")));
    stream.on("error", reject);
  });
}

const allFiles = [];
await walk(bundleDir, allFiles);
const artifacts = allFiles.filter(isArtifact).sort();
if (artifacts.length === 0) {
  console.error(`Tidak ada artefak installer ditemukan di ${bundleDir}`);
  process.exit(1);
}

const lines = [];
for (const file of artifacts) {
  const info = await stat(file);
  if (info.size === 0) {
    console.error(`Artefak kosong: ${file}`);
    process.exit(1);
  }
  const digest = await sha256(file);
  lines.push(`${digest}  ${path.basename(file)}`);
}
await writeFile(outputPath, `${lines.join("\n")}\n`, "utf8");
console.log(`Menulis ${lines.length} checksum ke ${outputPath}`);
for (const line of lines) {
  console.log(line);
}
