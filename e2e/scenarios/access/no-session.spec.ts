import { callError } from "../../support/api";
import { expect, scenario } from "../../support/fixtures";

scenario("список клиентов без сессии → 401 без тела ошибки", async ({ request }) => {
  expect(await callError(request, "clients/list", {})).toEqual({
    status: 401,
    contentType: "text/plain",
    code: null,
  });
});
