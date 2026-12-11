import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";
import ts from "typescript";

const source = await readFile(new URL("../src/lib/fileListSort.ts", import.meta.url), "utf8");
const { outputText } = ts.transpileModule(source, {
  compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022 },
});
const { sortFileList } = await import(`data:text/javascript;base64,${Buffer.from(outputText).toString("base64")}`);

const node = (id, name, overrides = {}) => ({
  id,
  name,
  is_directory: false,
  size: null,
  modified_at: null,
  mime_type: null,
  ...overrides,
});

function ids(nodes, column, direction) {
  return sortFileList(nodes, { column, direction }).map(({ id }) => id);
}

test("names sort naturally in both directions while preserving folders first and the source array", () => {
  const nodes = Object.freeze([
    node("ten", "File 10"),
    node("folder", "Z folder", { is_directory: true }),
    node("two", "file 2"),
  ]);
  assert.deepEqual(ids(nodes, "name", "ascending"), ["folder", "two", "ten"]);
  assert.deepEqual(ids(nodes, "name", "descending"), ["folder", "ten", "two"]);
  assert.deepEqual(nodes.map(({ id }) => id), ["ten", "folder", "two"]);
});

test("dates compare instants, keep equal rows stable, and leave missing or invalid dates last", () => {
  const nodes = [
    node("missing", "Unknown date"),
    node("recent", "Recent", { modified_at: "2026-12-10T02:00:00Z" }),
    node("older", "Older", { modified_at: "2026-12-09T22:30:00Z" }),
    node("tie", "Equal date", { modified_at: "2026-12-10T01:30:00+03:00" }),
    node("invalid", "Invalid date", { modified_at: "invalid" }),
  ];
  assert.deepEqual(ids(nodes, "modified", "ascending"), ["older", "tie", "recent", "missing", "invalid"]);
  assert.deepEqual(ids(nodes, "modified", "descending"), ["recent", "older", "tie", "missing", "invalid"]);
});

test("sizes compare bytes, distinguish zero from unknown, and keep equal sizes stable", () => {
  const nodes = [
    node("missing", "Unknown size"),
    node("large", "Large", { size: 20 }),
    node("zero", "Empty", { size: 0 }),
    node("tie", "Same size", { size: 20 }),
    node("negative", "Invalid size", { size: -1 }),
  ];
  assert.deepEqual(ids(nodes, "size", "ascending"), ["zero", "large", "tie", "missing", "negative"]);
  assert.deepEqual(ids(nodes, "size", "descending"), ["large", "tie", "zero", "missing", "negative"]);
});

test("types sort by the labels shown in the list, including fallback extensions", () => {
  const nodes = [
    node("extension", "ledger.csv"),
    node("pdf", "Receipt", { mime_type: "application/pdf" }),
    node("audio", "Voice note", { mime_type: "audio/mp4" }),
    node("folder", "Archives", { is_directory: true }),
  ];
  assert.deepEqual(ids(nodes, "type", "ascending"), ["folder", "audio", "extension", "pdf"]);
  assert.deepEqual(ids(nodes, "type", "descending"), ["folder", "pdf", "extension", "audio"]);
});
