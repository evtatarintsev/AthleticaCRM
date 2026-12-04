import { expect, test, type TestInfo } from "@playwright/test";
import { todayInOrg, tomorrowInOrg } from "./data";
import { newLabels, normalize, type Labels } from "./normalize";

/** Метки сценариев: у каждого теста свой счётчик, общий для всех его снимков. */
const labelsByTest = new WeakMap<TestInfo, Labels>();

/**
 * Сверяет нормализованное [value] со снимком [name] рядом со спекой (`__snapshots__`).
 * Снимок пишется только при явном `mise run e2e -- --update-snapshots` (политика — в `e2e/README.md`).
 * В проектах `scenarios` и `cabinet` часы стенда не сдвинуты, поэтому сегодняшняя и завтрашняя даты заменяются на
 * `<today>` и `<tomorrow>`.
 */
export function snap(name: string, value: unknown): void {
  const info = test.info();
  let labels = labelsByTest.get(info);
  if (labels === undefined) {
    labels = newLabels();
    labelsByTest.set(info, labels);
  }
  const json = JSON.stringify(normalize(value, labels), null, 2);
  const stable =
    info.project.name !== "time"
      ? json.replaceAll(todayInOrg(), "<today>").replaceAll(tomorrowInOrg(), "<tomorrow>")
      : json;
  expect(`${stable}\n`).toMatchSnapshot(`${name}.json`);
}
