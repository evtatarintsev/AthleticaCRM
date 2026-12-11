import { readFileSync, writeFileSync } from "node:fs";

import { createRequire } from "node:module";
import { pathToFileURL } from "node:url";

const require = createRequire(import.meta.url);
const requireFromReactFlow = createRequire(require.resolve("@xyflow/react"));
const systemEntry = pathToFileURL(requireFromReactFlow.resolve("@xyflow/system"));
const { version } = JSON.parse(readFileSync(new URL("../../package.json", systemEntry), "utf8"));
if (version !== "0.0.84") {
  throw new Error(`Проверьте поправку типов для @xyflow/system ${version}`);
}
const declarations = new URL("../esm/types/nodes.d.ts", systemEntry);
const source = readFileSync(declarations, "utf8");
const original = "= Omit<NodeType, 'measured'> & {";
const patched = "= Omit<NodeBase, 'measured'> & Omit<NodeType, 'measured'> & {";

// Для exactOptionalPropertyTypes TS не выводит ограничение NodeBase после Omit над параметром типа.
if (source.includes(original)) {
  writeFileSync(declarations, source.replace(original, patched));
} else if (!source.includes(patched)) {
  throw new Error("Проверьте поправку типов для установленной версии @xyflow/system");
}
