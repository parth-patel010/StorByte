import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";
import ts from "typescript";

const source = await readFile(new URL("../src/lib/imagePreview.ts", import.meta.url), "utf8");
const { outputText } = ts.transpileModule(source, {
  compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022 },
});
const { createImagePreviewController } = await import(
  `data:text/javascript;base64,${Buffer.from(outputText).toString("base64")}`
);

function deferred() {
  let resolve;
  let reject;
  const promise = new Promise((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

test("ignores out-of-order stale response when a newer selection starts", async () => {
  const revokedUrls = [];
  let createdCount = 0;
  const controller = createImagePreviewController({
    revokeObjectUrl: (url) => revokedUrls.push(url),
  });

  const slowFirst = deferred();
  const fastSecond = deferred();
  const applied = [];
  const errors = [];
  let busy = false;

  const firstLoad = controller.load("/slow.png", {
    readFilePreview: () => slowFirst.promise,
    createObjectUrl: (data) => `blob:test-${++createdCount}-${data.name}`,
    onStart: () => {
      busy = true;
    },
    onSuccess: (data, url) => applied.push({ name: data.name, url }),
    onError: (err) => errors.push(err),
    onSettled: () => {
      busy = false;
    },
  });

  const secondLoad = controller.load("/fast.png", {
    readFilePreview: () => fastSecond.promise,
    createObjectUrl: (data) => `blob:test-${++createdCount}-${data.name}`,
    onStart: () => {
      busy = true;
    },
    onSuccess: (data, url) => applied.push({ name: data.name, url }),
    onError: (err) => errors.push(err),
    onSettled: () => {
      busy = false;
    },
  });

  fastSecond.resolve({ name: "fast.png", data_base64: "", mime_type: "image/png" });
  await secondLoad;
  assert.equal(busy, false);
  assert.deepEqual(applied, [{ name: "fast.png", url: "blob:test-1-fast.png" }]);

  slowFirst.resolve({ name: "slow.png", data_base64: "", mime_type: "image/png" });
  await firstLoad;
  assert.deepEqual(applied, [{ name: "fast.png", url: "blob:test-1-fast.png" }]);
  assert.equal(errors.length, 0);
  assert.deepEqual(revokedUrls, []);
});

test("closing preview during pending load keeps preview dismissed and revokes any stale URL created", async () => {
  const revokedUrls = [];
  let createdCount = 0;
  const controller = createImagePreviewController({
    revokeObjectUrl: (url) => revokedUrls.push(url),
  });

  const pending = deferred();
  const applied = [];
  let busy = false;

  const loadPromise = controller.load("/large.png", {
    readFilePreview: () => pending.promise,
    createObjectUrl: (data) => {
      // Simulate close occurring before object URL creation completes or is committed.
      const url = `blob:test-${++createdCount}-${data.name}`;
      return url;
    },
    onStart: () => {
      busy = true;
    },
    onSuccess: (data, url) => applied.push({ name: data.name, url }),
    onError: () => {},
    onSettled: () => {
      busy = false;
    },
  });

  controller.cancel();
  busy = false;

  pending.resolve({ name: "large.png", data_base64: "", mime_type: "image/png" });
  await loadPromise;

  assert.equal(applied.length, 0);
  assert.equal(busy, false);
  assert.deepEqual(revokedUrls, []);

  // Also verify revocation if cancellation occurs right as an object URL is produced.
  const secondPending = deferred();
  const secondPromise = controller.load("/race.png", {
    readFilePreview: () => secondPending.promise,
    createObjectUrl: () => {
      controller.cancel();
      return "blob:stale-race-url";
    },
    onSuccess: (data, url) => applied.push({ name: data.name, url }),
    onError: () => {},
  });

  secondPending.resolve({ name: "race.png", data_base64: "", mime_type: "image/png" });
  await secondPromise;

  assert.equal(applied.length, 0);
  assert.deepEqual(revokedUrls, ["blob:stale-race-url"]);
});
