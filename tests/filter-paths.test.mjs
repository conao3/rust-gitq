import assert from "node:assert/strict";
import { test } from "node:test";
import { filterChangedPaths } from "../src/lib/filter-paths.ts";

const entries = [
  {
    path: "src/new.ts",
    displayPath: "src/new.ts",
    oldDisplayPath: "old/entry.ts",
  },
  {
    path: "docs/README.md",
    displayPath: "docs/README.md",
    oldDisplayPath: null,
  },
  {
    path: "opaque-path-key",
    displayPath: "src/\\xff.rs",
    oldDisplayPath: null,
  },
];

test("matches current and renamed paths case-insensitively", () => {
  assert.deepEqual(filterChangedPaths(entries, " OLD/ENTRY "), [entries[0]]);
  assert.deepEqual(filterChangedPaths(entries, "README"), [entries[1]]);
  assert.deepEqual(filterChangedPaths(entries, "src/"), [
    entries[0],
    entries[2],
  ]);
});

test("matches display names without interpreting patterns or opaque file keys", () => {
  assert.deepEqual(filterChangedPaths(entries, "\\xff"), [entries[2]]);
  assert.deepEqual(filterChangedPaths(entries, "*"), []);
  assert.deepEqual(filterChangedPaths(entries, "opaque-path-key"), []);
});

test("clearing a filter restores the original order", () => {
  assert.deepEqual(filterChangedPaths(entries, "   "), entries);
});

test("a non-UTF-8 file key survives a browse URL round-trip", async () => {
  const { defaultParseSearch, defaultStringifySearch } =
    await import("@tanstack/react-router");
  const file = "\0gitq:ff";
  assert.equal(defaultParseSearch(defaultStringifySearch({ file })).file, file);
});
