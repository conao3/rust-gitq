import assert from "node:assert/strict";
import { test } from "node:test";
import { diffSources, selectedLines } from "../src/lib/blame.ts";

const source = { path: "-file name", ref: null };

test("a cursor on the first line blames only that line at the displayed ref", () => {
  assert.deepEqual(
    selectedLines(source, {
      startLineNumber: 1,
      endLineNumber: 1,
      endColumn: 1,
    }),
    { ...source, start: 1, end: 1 },
  );
  assert.equal(selectedLines(source, null), null);
});

test("a whole-line selection excludes the next line at column one", () => {
  const selection = { startLineNumber: 3, endLineNumber: 6, endColumn: 1 };
  assert.deepEqual(selectedLines(source, selection), {
    ...source,
    start: 3,
    end: 5,
  });
  assert.deepEqual(selectedLines(source, { ...selection, endColumn: 2 }), {
    ...source,
    start: 3,
    end: 6,
  });
});

test("each side of a rename uses its own path and revision", () => {
  const file = { path: "new", oldPath: "old", status: "RENAMED" };
  assert.deepEqual(diffSources(file, "abc", "__working__"), {
    original: { path: "old", ref: "abc" },
    modified: { path: "new", ref: "__working__" },
  });
});

test("absent sides have no blame target", () => {
  const file = { path: "example", oldPath: null, status: "ADDED" };
  assert.equal(diffSources(file, "base", "head").original, null);
  const deleted = diffSources({ ...file, status: "DELETED" }, "base", "head");
  assert.deepEqual(deleted.original, { path: "example", ref: "base" });
  assert.equal(
    selectedLines(deleted.modified, {
      startLineNumber: 1,
      endLineNumber: 1,
      endColumn: 1,
    }),
    null,
  );
  assert.equal(
    diffSources({ ...file, status: "MODIFIED" }, null, "root").original,
    null,
  );
});
