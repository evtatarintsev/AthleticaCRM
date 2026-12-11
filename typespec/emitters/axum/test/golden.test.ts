// Golden tests: each test/cases/<name>/main.tsp is compiled and its output
// compared with test/cases/<name>/expected/. Emitter options come from test/cases/<name>/options.json if present.
// Run with UPDATE=1 to rewrite expected.
import { test } from "node:test";
import assert from "node:assert";
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { createTester, mockFile } from "@typespec/compiler/testing";

const root = resolve(import.meta.dirname, "../..");
const casesDir = join(root, "test/cases");
const update = process.env.UPDATE === "1";

// npm workspaces hoist the libraries into node_modules of typespec/, two levels up
const Tester = createTester(resolve(root, "../.."), { libraries: ["@typespec/http", "typespec-axum-emitter"] }).files({
  "contracts.tsp": readFileSync(resolve(root, "../../lib/contracts.tsp"), "utf8"),
  "contracts.js": mockFile.js(await import(new URL("../../../../lib/contracts.js", import.meta.url).href)),
});

function readTree(dir: string): Record<string, string> {
  const files: Record<string, string> = {};
  if (!existsSync(dir)) return files; // git keeps no empty dirs: a case with no output has no expected/
  for (const entry of readdirSync(dir, { recursive: true, withFileTypes: true })) {
    if (!entry.isFile()) continue;
    const path = join(entry.parentPath, entry.name);
    files[path.slice(dir.length + 1)] = readFileSync(path, "utf8");
  }
  return files;
}

for (const name of readdirSync(casesDir)) {
  test(name, async () => {
    const caseDir = join(casesDir, name);
    const expectedDir = join(caseDir, "expected");
    const optionsFile = join(caseDir, "options.json");
    const options = existsSync(optionsFile) ? JSON.parse(readFileSync(optionsFile, "utf8")) : {};
    const { outputs } = await Tester.emit("typespec-axum-emitter", options).compile(readFileSync(join(caseDir, "main.tsp"), "utf8"));

    if (update) {
      rmSync(expectedDir, { recursive: true, force: true });
      for (const [path, content] of Object.entries(outputs)) {
        mkdirSync(dirname(join(expectedDir, path)), { recursive: true });
        writeFileSync(join(expectedDir, path), content);
      }
      return;
    }

    const expected = readTree(expectedDir);
    assert.deepStrictEqual(Object.keys(outputs).sort(), Object.keys(expected).sort(), "file list");
    for (const path of Object.keys(expected)) {
      assert.strictEqual(outputs[path], expected[path], path);
    }
  });
}
