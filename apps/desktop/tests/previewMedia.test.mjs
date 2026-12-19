import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";

const srcPath = path.resolve("src/lib/previewMedia.ts");
const src = fs.readFileSync(srcPath, "utf8");

test("previewMedia module exports classifyPreviewKind and buildMountedDrivePath", () => {
  assert.match(src, /export function classifyPreviewKind/);
  assert.match(src, /export function buildMountedDrivePath/);
});

test("HomePage wires PDF iframe, HTML5 video streaming, and mounted-drive fallback", () => {
  const home = fs.readFileSync(path.resolve("src/pages/HomePage.tsx"), "utf8");
  assert.match(home, /getPreviewStreamUrl/);
  assert.match(home, /openInMountedDrive/);
  assert.match(home, /<video[\s\S]*preload="metadata"/);
  assert.match(home, /<iframe[\s\S]*streamTarget\.url/);
  assert.match(home, /Open in Mounted Drive|Open via Mounted Drive/);
});