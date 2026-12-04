import { uuidv7 } from "../../../crm/web/src/lib/uuid";
import { employee, otherOrganization } from "../../support/actors";
import { call, callError } from "../../support/api";
import { createCashAccount, createClient, rub } from "../../support/data";
import { balance, sell, SOLD_ON } from "./helpers";
import { expect, scenario } from "../../support/fixtures";
import { snap } from "../../support/snap";

scenario("M01 продажа без оплаты даёт долг на сумму продажи", async ({ owner, request }) => {
  const clientId = await createClient(request, "Вера");
  const cashAccountId = await createCashAccount(request, "Касса");
  const saleId = await sell(request, clientId, 1000);

  const { ledger, rubles } = await balance(request, clientId);
  expect(rubles).toEqual({ balance: -1000, debt: 1000, advance: 0 });
  const sale = await call(request, "sales/detail", { saleId });
  expect(sale.paymentState).toBe("UNPAID");
  snap("ledger", ledger);
  snap("sale", sale);

  const coach = await employee(owner, "Тренер");
  snap(
    "оплата без права принимать платежи",
    await callError(coach.api, "sales/create", {
      id: uuidv7(),
      clientId,
      soldOn: SOLD_ON,
      items: [{ name: "Разовое занятие", quantity: 1, unitPrice: rub(500) }],
      payment: { cash: [{ cashAccountId, amount: rub(500) }] },
    }),
  );
  const stranger = await otherOrganization();
  snap(
    "клиент другой организации",
    await callError(stranger.api, "sales/create", {
      id: uuidv7(),
      clientId,
      soldOn: SOLD_ON,
      items: [{ name: "Разовое занятие", quantity: 1, unitPrice: rub(500) }],
    }),
  );
  expect((await balance(request, clientId)).rubles.debt).toBe(1000);
});

scenario("M02 продажа с полной оплатой: долга нет, приход в кассе", async ({ request }) => {
  const clientId = await createClient(request, "Вера");
  const cashAccountId = await createCashAccount(request, "Касса");
  const saleId = await sell(request, clientId, 1000, { cashAccountId, paid: 1000 });

  expect((await balance(request, clientId)).rubles).toEqual({ balance: 0, debt: 0, advance: 0 });
  const sale = await call(request, "sales/detail", { saleId });
  expect(sale.paymentState).toBe("PAID");
  const accounts = await call(request, "finance/cash-accounts", undefined);
  expect(accounts.accounts.find((a) => a.id === cashAccountId)?.balance.minorUnits).toBe(100_000);
  snap("sale", sale);
  snap("cash-accounts", accounts);
});

scenario("M03 частичная оплата уменьшает долг, переплата уходит в аванс", async ({ request }) => {
  const clientId = await createClient(request, "Вера");
  const cashAccountId = await createCashAccount(request, "Касса");
  const saleId = await sell(request, clientId, 1000);
  const pay = (rubles: number) => ({
    saleId,
    occurredOn: SOLD_ON,
    payment: { cash: [{ cashAccountId, amount: rub(rubles) }] },
  });

  await call(request, "sales/pay", pay(300));
  expect((await balance(request, clientId)).rubles).toEqual({
    balance: -700,
    debt: 700,
    advance: 0,
  });
  const partial = await call(request, "sales/detail", { saleId });
  expect(partial.paymentState).toBe("PARTIAL");
  snap("sale после частичной оплаты", partial);
  snap("нулевая оплата", await callError(request, "sales/pay", pay(0)));

  await call(request, "sales/pay", pay(800));
  const { ledger, rubles } = await balance(request, clientId);
  expect(rubles).toEqual({ balance: 100, debt: 0, advance: 100 });
  expect((await call(request, "sales/detail", { saleId })).paymentState).toBe("PAID");
  snap("ledger после переплаты", ledger);
});

scenario("M04 отмена неоплаченной продажи снимает долг", async ({ request }) => {
  const clientId = await createClient(request, "Вера");
  const saleId = await sell(request, clientId, 1000);

  await call(request, "sales/cancel", { saleId, reason: "Ошибка кассира" });

  expect((await balance(request, clientId)).rubles).toEqual({ balance: 0, debt: 0, advance: 0 });
  snap("sale", await call(request, "sales/detail", { saleId }));
  snap("ledger", (await balance(request, clientId)).ledger);
  snap("повторная отмена", await callError(request, "sales/cancel", { saleId, reason: "Ещё раз" }));
});

scenario("M05 возврат по оплаченной продаже выдаёт деньги из кассы", async ({ request }) => {
  const clientId = await createClient(request, "Вера");
  const cashAccountId = await createCashAccount(request, "Касса");
  const saleId = await sell(request, clientId, 1000, { cashAccountId, paid: 1000 });

  await call(request, "sales/return", {
    saleId,
    amount: rub(400),
    reason: "Не пришёл",
    cashAccountId,
  });

  const sale = await call(request, "sales/detail", { saleId });
  expect(sale.returned.minorUnits).toBe(40_000);
  const accounts = await call(request, "finance/cash-accounts", undefined);
  expect(accounts.accounts.find((a) => a.id === cashAccountId)?.balance.minorUnits).toBe(60_000);
  snap("sale", sale);
  snap("ledger", (await balance(request, clientId)).ledger);
  snap(
    "возврат больше оплаченного",
    await callError(request, "sales/return", {
      saleId,
      amount: rub(700),
      reason: "Слишком много",
      cashAccountId,
    }),
  );
});
