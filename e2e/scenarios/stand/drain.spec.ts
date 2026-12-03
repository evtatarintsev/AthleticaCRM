import { drain } from "../../support/hooks";
import { expect, scenario } from "../../support/fixtures";
import { mailFor } from "../../support/mailbox";

scenario("после drain письмо регистрации уже в Mailpit", async ({ owner, request }) => {
  await drain(request);

  // фоновая рассылка ходит раз в 10 с: за 2 с письмо найдётся, только если его доставил drain
  const link = await mailFor(
    request,
    owner.email,
    /(https:\/\/app\.e2e\.test\/confirm-email\S+)/,
    2_000,
  );
  expect(link).toContain("token=");
});
