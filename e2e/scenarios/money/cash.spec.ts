import { uuidv7 } from "../../../crm/web/src/lib/uuid";
import { employee, otherOrganization } from "../../support/actors";
import { call, callError } from "../../support/api";
import { createCashAccount, createClient, rub } from "../../support/data";
import { expect, scenario } from "../../support/fixtures";
import { snap } from "../../support/snap";
import { balance, cashBalance, createArticle, lastEntry, sell, SOLD_ON } from "./helpers";

/** Период январских операций сценариев. */
const JANUARY = { from: "2026-01-01", to: "2026-01-31" };

scenario("M06 сторно оплаты возвращает долг и забирает деньги из кассы", async ({ request }) => {
  const clientId = await createClient(request, "Вера");
  const cashAccountId = await createCashAccount(request, "Касса");
  const saleId = await sell(request, clientId, 1000);
  await call(request, "sales/pay", {
    saleId,
    occurredOn: SOLD_ON,
    payment: { cash: [{ cashAccountId, amount: rub(1000) }] },
  });
  const paymentId = await lastEntry(request, clientId, "PAYMENT");

  await call(request, "finance/payments/reverse", { transactionId: paymentId, reason: "Ошибка" });

  expect((await balance(request, clientId)).rubles).toEqual({
    balance: -1000,
    debt: 1000,
    advance: 0,
  });
  expect(await cashBalance(request, cashAccountId)).toBe(0);
  snap("ledger", (await balance(request, clientId)).ledger);
  snap(
    "повторное сторно",
    await callError(request, "finance/payments/reverse", {
      transactionId: paymentId,
      reason: "Ещё раз",
    }),
  );
  const stranger = await otherOrganization();
  snap(
    "оплата другой организации",
    await callError(stranger.api, "finance/payments/reverse", {
      transactionId: paymentId,
      reason: "Чужое",
    }),
  );
  expect((await balance(request, clientId)).rubles.debt).toBe(1000);
});

scenario("M07 сторно прихода восстанавливает остаток кассы", async ({ request }) => {
  const cashAccountId = await createCashAccount(request, "Касса");
  const articleId = await createArticle(request, "Аренда зала", "INCOME");
  await call(request, "finance/income", {
    cashAccountId,
    articleId,
    amount: rub(500),
    occurredOn: SOLD_ON,
    counterpartyText: "Арендатор",
  });
  const journal = await call(request, "finance/journal", JANUARY);
  const incomeId = journal.entries[0]?.id ?? "";

  await call(request, "finance/operations/reverse", { transactionId: incomeId, reason: "Ошибка" });

  expect(await cashBalance(request, cashAccountId)).toBe(0);
  snap("journal", await call(request, "finance/journal", JANUARY));
  snap(
    "повторное сторно",
    await callError(request, "finance/operations/reverse", {
      transactionId: incomeId,
      reason: "Ещё раз",
    }),
  );
});

scenario("M10 приход и расход по статьям меняют остаток кассы", async ({ owner, request }) => {
  const cashAccountId = await createCashAccount(request, "Касса");
  const income = await createArticle(request, "Аренда зала", "INCOME");
  const expense = await createArticle(request, "Хозтовары", "EXPENSE");

  await call(request, "finance/income", {
    cashAccountId,
    articleId: income,
    amount: rub(2000),
    occurredOn: SOLD_ON,
  });
  await call(request, "finance/expense", {
    cashAccountId,
    articleId: expense,
    amount: rub(500),
    occurredOn: SOLD_ON,
    comment: "Мыло",
  });

  expect(await cashBalance(request, cashAccountId)).toBe(1500);
  const journal = await call(request, "finance/journal", JANUARY);
  expect(journal.receipts.minorUnits - journal.expenses.minorUnits).toBe(1500_00);
  snap("journal", journal);

  await call(request, "finance/cash-articles/archive", { id: expense, archived: true });
  snap(
    "расход по архивной статье",
    await callError(request, "finance/expense", {
      cashAccountId,
      articleId: expense,
      amount: rub(100),
      occurredOn: SOLD_ON,
    }),
  );
  const coach = await employee(owner, "Тренер");
  snap(
    "приход без прав",
    await callError(coach.api, "finance/income", {
      cashAccountId,
      articleId: income,
      amount: rub(100),
      occurredOn: SOLD_ON,
    }),
  );
  expect(await cashBalance(request, cashAccountId)).toBe(1500);
});

scenario("M11 перевод между кассами сохраняет общую сумму", async ({ request }) => {
  const cash = await createCashAccount(request, "Касса");
  const bank = uuidv7();
  await call(request, "finance/cash-accounts/save", { id: bank, name: "Банк", kind: "BANK" });
  await call(request, "finance/income", {
    cashAccountId: cash,
    articleId: await createArticle(request, "Аренда зала", "INCOME"),
    amount: rub(1000),
    occurredOn: SOLD_ON,
  });

  await call(request, "finance/transfer", {
    fromCashAccountId: cash,
    toCashAccountId: bank,
    amount: rub(300),
    occurredOn: SOLD_ON,
  });

  expect([await cashBalance(request, cash), await cashBalance(request, bank)]).toEqual([700, 300]);
  const accounts = await call(request, "finance/cash-accounts", undefined);
  expect(accounts.total.minorUnits).toBe(1000_00);
  snap("cash-accounts", accounts);
  snap(
    "перевод в ту же кассу",
    await callError(request, "finance/transfer", {
      fromCashAccountId: cash,
      toCashAccountId: cash,
      amount: rub(100),
      occurredOn: SOLD_ON,
    }),
  );
});

scenario("M12 кассы: входящий остаток, переименование, архив", async ({ owner, request }) => {
  const id = uuidv7();
  await call(request, "finance/cash-accounts/save", {
    id,
    name: "Сейф",
    kind: "CASH",
    openingBalance: rub(2500),
    openingOn: "2026-01-01",
  });
  await call(request, "finance/cash-accounts/save", { id, name: "Сейф офиса", kind: "CASH" });
  await call(request, "finance/cash-accounts/archive", { id, archived: true });

  const accounts = await call(request, "finance/cash-accounts", undefined);
  expect(await cashBalance(request, id)).toBe(2500);
  snap("cash-accounts", accounts);
  const coach = await employee(owner, "Тренер");
  snap(
    "касса без прав",
    await callError(coach.api, "finance/cash-accounts/save", {
      id: uuidv7(),
      name: "Своя касса",
      kind: "CASH",
    }),
  );
});

scenario("M13 статьи ДДС: создание, вложенность, архив", async ({ owner, request }) => {
  const group = uuidv7();
  await call(request, "finance/cash-articles/save", {
    id: group,
    name: "Сдача помещений",
    direction: "INCOME",
    isGroup: true,
  });
  const child = uuidv7();
  await call(request, "finance/cash-articles/save", {
    id: child,
    name: "Аренда зала",
    direction: "INCOME",
    parentId: group,
  });
  await call(request, "finance/cash-articles/archive", { id: child, archived: true });

  snap("cash-articles", await call(request, "finance/cash-articles", undefined));
  const coach = await employee(owner, "Тренер");
  snap(
    "статья без прав",
    await callError(coach.api, "finance/cash-articles/save", {
      id: uuidv7(),
      name: "Своя статья",
      direction: "EXPENSE",
    }),
  );
});

scenario("M14 журнал операций с фильтрами", async ({ owner, request }) => {
  const clientId = await createClient(request, "Вера");
  const cashAccountId = await createCashAccount(request, "Касса");
  await sell(request, clientId, 1000, { cashAccountId, paid: 1000 });
  await call(request, "finance/expense", {
    cashAccountId,
    articleId: await createArticle(request, "Хозтовары", "EXPENSE"),
    amount: rub(200),
    occurredOn: "2026-01-20",
  });

  const all = await call(request, "finance/journal", JANUARY);
  expect(all.count).toBe(2);
  snap("journal", all);
  snap("только оплаты", await call(request, "finance/journal", { ...JANUARY, kinds: ["PAYMENT"] }));
  snap("по клиенту", await call(request, "finance/journal", { ...JANUARY, clientId }));
  const coach = await employee(owner, "Тренер");
  snap("журнал без прав", await callError(coach.api, "finance/journal", JANUARY));
});

scenario("M15 ДДС по месяцам и статьям", async ({ owner, request }) => {
  const clientId = await createClient(request, "Вера");
  const cashAccountId = await createCashAccount(request, "Касса");
  await sell(request, clientId, 1000, { cashAccountId, paid: 1000 });
  await call(request, "finance/expense", {
    cashAccountId,
    articleId: await createArticle(request, "Хозтовары", "EXPENSE"),
    amount: rub(200),
    occurredOn: "2026-02-03",
  });

  const report = await call(request, "finance/cash-flow", {
    from: "2026-01-01",
    to: "2026-02-28",
  });
  expect([
    report.receipts.minorUnits,
    report.expenses.minorUnits,
    report.closing.minorUnits,
  ]).toEqual([1000_00, 200_00, 800_00]);
  snap("cash-flow", report);
  const coach = await employee(owner, "Тренер");
  snap(
    "ДДС без прав",
    await callError(coach.api, "finance/cash-flow", { from: "2026-01-01", to: "2026-02-28" }),
  );
});
