import { expect, test, type TestInfo } from "@playwright/test";
import { newLabels, normalize, type Labels } from "./normalize";

/** Метки сценариев: у каждого теста свой счётчик, общий для всех его снимков. */
const labelsByTest = new WeakMap<TestInfo, Labels>();

/**
 * Сверяет нормализованное [value] со снимком [name] рядом со спекой (`__snapshots__`).
 * Снимок пишется только при явном `mise run e2e -- --update-snapshots` (политика — в `e2e/README.md`).
 */
export function snap(name: string, value: unknown): void {
  const info = test.info();
  let labels = labelsByTest.get(info);
  if (labels === undefined) {
    labels = newLabels();
    labelsByTest.set(info, labels);
  }
  expect(`${JSON.stringify(normalize(value, labels), null, 2)}\n`).toMatchSnapshot(`${name}.json`);
}
