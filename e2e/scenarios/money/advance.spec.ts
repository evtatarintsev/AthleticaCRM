import { otherOrganization } from "../../support/actors";
import { call, callError } from "../../support/api";
import { createCashAccount, createClient, rub } from "../../support/data";
import { expect, scenario } from "../../support/fixtures";
import { snap } from "../../support/snap";
import { balance, cashBalance, sell, SOLD_ON } from "./helpers";

scenario("M08 аванс: пополнение, выплата, корректировка", async ({ request }) => {
  const clientId = await createClient(request, "Вера");
  const cashAccountId = await createCashAccount(request, "Касса");

  await call(request, "finance/advance/top-up", {
    clientId,
    occurredOn: SOLD_ON,
    payment: { cash: [{ cashAccountId, amount: rub(1000) }] },
  });
  await call(request, "finance/advance/payout", {
    clientId,
    cashAccountId,
    amount: rub(300),
    occurredOn: SOLD_ON,
  });
  await call(request, "finance/advance/adjust", {
    clientId,
    amount: rub(-200),
    comment: "Списание за потерянный ключ",
  });

  const { ledger, rubles } = await balance(request, clientId);
  expect(rubles).toEqual({ balance: 500, debt: 0, advance: 500 });
  expect(await cashBalance(request, cashAccountId)).toBe(700);
  snap("ledger", ledger);
  snap(
    "выплата больше аванса",
    await callError(request, "finance/advance/payout", {
      clientId,
      cashAccountId,
      amount: rub(900),
      occurredOn: SOLD_ON,
    }),
  );
  snap(
    "пополнение на ноль",
    await callError(request, "finance/advance/top-up", {
      clientId,
      occurredOn: SOLD_ON,
      payment: { cash: [{ cashAccountId, amount: rub(0) }] },
    }),
  );
  expect((await balance(request, clientId)).rubles.advance).toBe(500);
});

scenario("M09 оплата долга авансом и варианты оплаты клиента", async ({ request }) => {
  const clientId = await createClient(request, "Вера");
  const cashAccountId = await createCashAccount(request, "Касса");
  await call(request, "finance/advance/top-up", {
    clientId,
    occurredOn: SOLD_ON,
    payment: { cash: [{ cashAccountId, amount: rub(400) }] },
  });
  const saleId = await sell(request, clientId, 1000);

  snap("варианты оплаты", await call(request, "finance/client-payment-options", { clientId }));
  await call(request, "sales/pay", {
    saleId,
    occurredOn: SOLD_ON,
    payment: { fromAdvance: rub(400) },
  });

  expect((await balance(request, clientId)).rubles).toEqual({
    balance: -600,
    debt: 600,
    advance: 0,
  });
  expect(await cashBalance(request, cashAccountId)).toBe(400);
  snap("ledger", (await balance(request, clientId)).ledger);
  snap(
    "аванса не хватает",
    await callError(request, "sales/pay", {
      saleId,
      occurredOn: SOLD_ON,
      payment: { fromAdvance: rub(100) },
    }),
  );
  const stranger = await otherOrganization();
  snap(
    "клиент другой организации",
    await callError(stranger.api, "finance/client-payment-options", { clientId }),
  );
});
