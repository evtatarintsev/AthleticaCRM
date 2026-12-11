import { readFileSync, writeFileSync } from "node:fs";

const declarations = new URL(
  "../node_modules/@xyflow/system/dist/esm/types/nodes.d.ts",
  import.meta.url,
);
const source = readFileSync(declarations, "utf8");
const original = "= Omit<NodeType, 'measured'> & {";
const patched = "= Omit<NodeBase, 'measured'> & Omit<NodeType, 'measured'> & {";

// Для exactOptionalPropertyTypes TS не выводит ограничение NodeBase после Omit над параметром типа.
if (source.includes(original)) {
  writeFileSync(declarations, source.replace(original, patched));
} else if (!source.includes(patched)) {
  throw new Error("Проверьте поправку типов для установленной версии @xyflow/system");
}
