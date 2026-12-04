// Diagnostics of the fuzz library that golden cases cannot express (a failed compile has no output).
import { test } from "node:test";
import assert from "node:assert";
import { resolve } from "node:path";
import { createTester } from "@typespec/compiler/testing";

const Tester = createTester(resolve(import.meta.dirname, "../../../.."), {
  libraries: ["@typespec/http", "typespec-fuzz-emitter"],
});

test("@noFuzz with a blank reason is an error", async () => {
  const diagnostics = await Tester.diagnose(`
    import "@typespec/http";
    import "typespec-fuzz-emitter";
    using Http;
    using TypeSpec.Fuzz;
    @service namespace Demo;
    @route("/x") @noFuzz("  ") @post op x(): void;
  `);
  assert.deepStrictEqual(
    diagnostics.map((d) => d.code),
    ["typespec-fuzz-emitter/blank-reason"],
  );
});
