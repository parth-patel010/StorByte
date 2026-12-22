import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";
import ts from "typescript";

const source = await readFile(
  new URL("../src/lib/latestRequest.ts", import.meta.url),
  "utf8",
);

const { outputText } = ts.transpileModule(source, {
  compilerOptions: {
    module: ts.ModuleKind.ESNext,
    target: ts.ScriptTarget.ES2022,
  },
});

const { createLatestRequestGuard } = await import(
  `data:text/javascript;base64,${Buffer.from(outputText).toString("base64")}`
);

test("only the latest request is considered current", () => {
  const guard = createLatestRequestGuard();

  const firstRequest = guard.next();
  assert.equal(guard.isCurrent(firstRequest), true);

  const secondRequest = guard.next();
  assert.equal(guard.isCurrent(firstRequest), false);
  assert.equal(guard.isCurrent(secondRequest), true);
});

test("invalidating a request makes it stale", () => {
  const guard = createLatestRequestGuard();

  const request = guard.next();
  guard.invalidate();

  assert.equal(guard.isCurrent(request), false);
});
