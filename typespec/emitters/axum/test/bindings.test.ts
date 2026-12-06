// Golden test of typespec/bindings/rust.tsp: every type bound in kotlin.tsp is bound in rust.tsp too
// (a type bound for Kotlin only would be generated as a new Rust type instead of the core one), and
// the full list of Rust bindings matches test/bindings.expected. Run with UPDATE=1 to rewrite it.
import { test } from "node:test";
import assert from "node:assert";
import { readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const root = resolve(import.meta.dirname, "../..");
const bindingsDir = resolve(root, "../../bindings");
const expectedFile = join(root, "test/bindings.expected");

function bindings(file: string, decorator: string): Map<string, string> {
  const source = readFileSync(join(bindingsDir, file), "utf8");
  const pattern = new RegExp(`^@@${decorator}\\(([\\w.]+),\\s*"([^"]+)"\\);`, "gm");
  return new Map([...source.matchAll(pattern)].map((m) => [m[1], m[2]]));
}

test("rust.tsp binds every type of kotlin.tsp", () => {
  const rust = bindings("rust.tsp", "rustType");
  const missing = [...bindings("kotlin.tsp", "kotlinType").keys()].filter((name) => !rust.has(name));
  assert.deepStrictEqual(missing, [], "bound in kotlin.tsp, not in rust.tsp");
});

test("rust.tsp bindings", () => {
  const list = [...bindings("rust.tsp", "rustType")].map(([name, path]) => `${name} -> ${path}\n`).join("");
  if (process.env.UPDATE === "1") {
    writeFileSync(expectedFile, list);
    return;
  }
  assert.strictEqual(list, readFileSync(expectedFile, "utf8"));
});
