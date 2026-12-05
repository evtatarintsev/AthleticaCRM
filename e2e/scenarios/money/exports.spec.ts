import { anonymous, employee } from "../../support/actors";
import { call, callError, download } from "../../support/api";
import { addToGroup, createCashAccount, createClient, createGroup, rub } from "../../support/data";
import { expect, scenario } from "../../support/fixtures";
import { snap } from "../../support/snap";
import { createArticle, sell } from "./helpers";

/** Январь и февраль операций сценариев. */
const PERIOD = { from: "2026-01-01", to: "2026-02-28" };

/** XLSX — zip-архив: тип содержимого и непустой файл. */
const XLSX = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

scenario("M20 M21 выгрузки журнала и ДДС совпадают с экранами", async ({ owner, request }) => {
  const clientId = await createClient(request, "Вера");
  const cashAccountId = await createCashAccount(request, "Касса");
  await sell(request, clientId, 1000, { cashAccountId, paid: 1000 });
  await call(request, "finance/expense", {
    cashAccountId,
    articleId: await createArticle(request, "Хозтовары", "EXPENSE"),
    amount: rub(200),
    occurredOn: "2026-02-03",
    comment: '=SUM(A1), "кавычки"',
  });

  const journal = await download(request, "finance/journal/export", PERIOD);
  expect(journal.contentType).toBe("text/csv");
  expect(journal.rows.length).toBe(1 + (await call(request, "finance/journal", PERIOD)).count);
  snap("journal.csv", journal.rows);
  const cashFlow = await download(request, "finance/cash-flow/export", PERIOD);
  snap("cash-flow.csv", cashFlow.rows);

  const xlsx = await download(request, "finance/journal/export", PERIOD, "xlsx");
  expect(xlsx.contentType).toBe(XLSX);
  expect(xlsx.size).toBeGreaterThan(0);
  const coach = await employee(owner, "Тренер");
  snap("журнал без прав", await callError(coach.api, "finance/journal/export", PERIOD));
});

scenario("M22 табличный отчёт и его выгрузка", async ({ owner, request }) => {
  const clientId = await createClient(request, "Вера");
  const cashAccountId = await createCashAccount(request, "Касса");
  await sell(request, clientId, 1000, { cashAccountId, paid: 600 });
  const filter = PERIOD;

  const table = await call(request, "reports/table", filter);
  snap("table", table);
  snap("без даты конца", await callError(request, "reports/table", { from: PERIOD.from }));
  const file = await download(request, "reports/table/export", { filter, format: "csv" });
  expect(file.rows.length).toBe(1 + table.rows.length);
  snap("table.csv", file.rows);
  const coach = await employee(owner, "Тренер");
  snap("отчёт без прав", await callError(coach.api, "reports/table", filter));
});

scenario("M23 выгрузка клиентов с выбранными колонками", async ({ owner, request }) => {
  const group = await createGroup(request, "Взрослые");
  const vera = await createClient(request, "Вера");
  await addToGroup(request, vera, group);
  await createClient(request, '=HYPERLINK("x")');
  await sell(request, vera, 1000);

  const csv = await download(request, "clients/export", {
    fields: ["gender", "groups", "balance", "unknown"],
  });
  expect(csv.rows[0]).toEqual(["Имя", "Пол", "Группы", "Баланс"]);
  expect(csv.rows.find((row) => row[0] === "Вера")?.[3]).toBe("-1000.00");
  snap("clients.csv", csv.rows);
  const xlsx = await download(request, "clients/export", { fields: ["balance"] }, "xlsx");
  expect(xlsx.contentType).toBe(XLSX);
  const stranger = await anonymous();
  snap("без сессии", await callError(stranger, "clients/export", { fields: ["balance"] }));
  await stranger.dispose();
  const coach = await employee(owner, "Тренер");
  snap(
    "баланс без права на баланс клиентов",
    await callError(coach.api, "clients/export", { fields: ["gender", "balance"] }),
  );
  const withoutBalance = await download(coach.api, "clients/export", { fields: ["gender"] });
  expect(withoutBalance.rows[0]).toEqual(["Имя", "Пол"]);
});
