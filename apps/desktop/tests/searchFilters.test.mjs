import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";
import ts from "typescript";

const source = await readFile(new URL("../src/lib/searchFilters.ts", import.meta.url), "utf8");
const { outputText } = ts.transpileModule(source, {
  compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022 },
});
const {
  DEFAULT_SEARCH_FILTERS,
  classifyNodeFileType,
  describeActiveSearchFilters,
  filterSearchResults,
  hasActiveSearchFilters,
} = await import(`data:text/javascript;base64,${Buffer.from(outputText).toString("base64")}`);

const makeNode = (id, name, overrides = {}) => ({
  id,
  name,
  account_id: "acc-1",
  is_directory: false,
  mime_type: null,
  ...overrides,
});

const SAMPLE_NODES = Object.freeze([
  makeNode(1, "Work Docs", { account_id: "acc-1", is_directory: true }),
  makeNode(2, "Roadmap.pdf", { account_id: "acc-1", mime_type: "application/pdf" }),
  makeNode(3, "Logo.png", { account_id: "acc-1", mime_type: "image/png" }),
  makeNode(4, "Personal Photos", { account_id: "acc-2", is_directory: true }),
  makeNode(5, "Vacation.jpg", { account_id: "acc-2", mime_type: "image/jpeg" }),
  makeNode(6, "Budget.xlsx", { account_id: "acc-2" }),
  makeNode(7, "Demo.mp4", { account_id: "acc-2", mime_type: "video/mp4" }),
]);

test("default unfiltered search preserves all results and does not mutate input", () => {
  assert.equal(hasActiveSearchFilters(DEFAULT_SEARCH_FILTERS), false);
  const filtered = filterSearchResults(SAMPLE_NODES, DEFAULT_SEARCH_FILTERS);
  assert.deepEqual(
    filtered.map((n) => n.id),
    [1, 2, 3, 4, 5, 6, 7],
  );
});

test("filtering by connected account limits results to that account", () => {
  const filters = { ...DEFAULT_SEARCH_FILTERS, accountId: "acc-2" };
  assert.equal(hasActiveSearchFilters(filters), true);
  assert.deepEqual(
    filterSearchResults(SAMPLE_NODES, filters).map((n) => n.id),
    [4, 5, 6, 7],
  );
});

test("filtering by file type keeps folders by default and hides folders when requested", () => {
  const withFolders = { ...DEFAULT_SEARCH_FILTERS, fileType: "images", includeFolders: true };
  assert.deepEqual(
    filterSearchResults(SAMPLE_NODES, withFolders).map((n) => n.id),
    [1, 3, 4, 5],
  );

  const filesOnly = { ...DEFAULT_SEARCH_FILTERS, fileType: "images", includeFolders: false };
  assert.deepEqual(
    filterSearchResults(SAMPLE_NODES, filesOnly).map((n) => n.id),
    [3, 5],
  );
});

test("folders filter returns only directories", () => {
  const foldersOnly = { ...DEFAULT_SEARCH_FILTERS, fileType: "folders" };
  assert.deepEqual(
    filterSearchResults(SAMPLE_NODES, foldersOnly).map((n) => n.id),
    [1, 4],
  );
});

test("combining account and file type filters narrows results and handles no-match states", () => {
  const combined = { accountId: "acc-2", fileType: "documents", includeFolders: false };
  assert.deepEqual(
    filterSearchResults(SAMPLE_NODES, combined).map((n) => n.id),
    [6],
  );

  const noMatch = { accountId: "acc-1", fileType: "videos", includeFolders: false };
  assert.deepEqual(filterSearchResults(SAMPLE_NODES, noMatch), []);

  // Clearing filters restores all matches
  assert.deepEqual(
    filterSearchResults(SAMPLE_NODES, DEFAULT_SEARCH_FILTERS).map((n) => n.id),
    [1, 2, 3, 4, 5, 6, 7],
  );
});

test("classifyNodeFileType and describeActiveSearchFilters format metadata accurately", () => {
  assert.equal(classifyNodeFileType(makeNode(10, "notes.md")), "documents");
  assert.equal(classifyNodeFileType(makeNode(11, "archive.zip")), "archives");
  assert.equal(classifyNodeFileType(makeNode(12, "track.mp3")), "audio");
  assert.equal(classifyNodeFileType(makeNode(13, "binary.bin")), "other");

  const accounts = [
    { id: "acc-1", email: "work@example.com" },
    { id: "acc-2", email: "personal@example.com" },
  ];
  assert.deepEqual(
    describeActiveSearchFilters(
      { accountId: "acc-1", fileType: "images", includeFolders: true },
      accounts,
    ),
    ["Account: work@example.com", "Type: Images + Folders"],
  );
  assert.deepEqual(
    describeActiveSearchFilters(
      { accountId: "all", fileType: "images", includeFolders: false },
      accounts,
    ),
    ["Type: Images only"],
  );
});
