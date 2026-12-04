// Неподдержанная конструкция спеки — ошибка эмиттера, а не молчаливый пропуск.
import { test } from "node:test";
import assert from "node:assert";
import { resolve } from "node:path";
import { createTester } from "@typespec/compiler/testing";

const Tester = createTester(resolve(import.meta.dirname, "../../../.."), {
  libraries: ["@typespec/http", "typespec-kotlin-client-emitter"],
});

const cases: Record<string, string> = {
  "path parameter": `@route("/items/{id}") @get op item(@path id: string): void;`,
  "union without @discriminated": `union Id { string, int32 } model Item { id: Id; } @route("/item") @get op item(): Item;`,
  "anonymous model": `@route("/item") @get op item(): { name: string };`,
  "query parameter of a model type": `model Filter { name: string; } @route("/items") @get op items(@query filter: Filter): void;`,
};

for (const [name, code] of Object.entries(cases)) {
  test(name, async () => {
    const diagnostics = await Tester.emit("typespec-kotlin-client-emitter").diagnose(
      `import "@typespec/http"; using Http; @service namespace Demo; ${code}`,
    );
    assert.ok(
      diagnostics.some((d) => d.code === "typespec-kotlin-client-emitter/unsupported"),
      diagnostics.map((d) => d.message).join("\n"),
    );
  });
}
