import { anonymous } from "../../support/actors";
import { callError } from "../../support/api";
import { expect, scenario } from "../../support/fixtures";

scenario("P01 список клиентов без сессии → 401 без тела ошибки", async () => {
  const request = await anonymous();
  expect(await callError(request, "clients/list", {})).toEqual({
    status: 401,
    contentType: "text/plain",
    code: null,
  });
  await request.dispose();
});
