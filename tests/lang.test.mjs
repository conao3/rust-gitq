import assert from "node:assert/strict";
import { test } from "node:test";
import { getLang } from "../src/lib/lang.ts";

test("detects languages by file name and extension regardless of case", () => {
  assert.equal(getLang("src/main.rs"), "rust");
  assert.equal(getLang("docs/README.MD"), "markdown");
  assert.equal(getLang("analysis.R"), "r");
  assert.equal(getLang("src/App.tsx"), "typescript");
  assert.equal(getLang("src/App.jsx"), "javascript");
  assert.equal(getLang("Dockerfile"), "dockerfile");
});

test("returns no language for unknown extensions and object member names", () => {
  for (const name of ["LICENSE", "a.unknown", "a.constructor", "a.__proto__"]) {
    assert.equal(getLang(name), undefined, name);
  }
});
