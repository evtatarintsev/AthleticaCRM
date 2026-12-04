import { otherOrganization } from "../../support/actors";
import { call, callError } from "../../support/api";
import { expect, scenario } from "../../support/fixtures";
import { snap } from "../../support/snap";

scenario("A08 контроль посещаемости организации", async ({ request }) => {
  snap("по умолчанию", await call(request, "org/attendance-control", undefined));
  const updated = await call(request, "org/attendance-control/update", {
    overdueTaskEnabled: false,
    overdueTaskDelayMinutes: 7 * 24 * 60,
  });
  snap("после изменения", updated);
  expect(await call(request, "org/attendance-control", undefined)).toEqual(updated);

  snap(
    "окно длиннее недели",
    await callError(request, "org/attendance-control/update", {
      overdueTaskEnabled: true,
      overdueTaskDelayMinutes: 7 * 24 * 60 + 1,
    }),
  );
  const stranger = await otherOrganization();
  expect(await call(stranger.api, "org/attendance-control", undefined)).toEqual({
    overdueTaskEnabled: true,
    overdueTaskDelayMinutes: 120,
  });
  expect(await call(request, "org/attendance-control", undefined)).toEqual(updated);
});
