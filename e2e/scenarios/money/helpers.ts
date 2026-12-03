import type { APIRequestContext } from "@playwright/test";
import { uuidv7 } from "../../../crm/web/src/lib/uuid";
import { call } from "../../support/api";
import { rub } from "../../support/data";

/** Дата продаж сценариев: постоянная, чтобы снимки не зависели от дня прогона. */
export const SOLD_ON = "2026-01-15";

/** Продаёт клиенту [clientId] услугу «Разовое занятие» на [price] рублей; с [cashAccountId] — сразу оплачивает [paid]. */
export async function sell(
  request: APIRequestContext,
  clientId: string,
  price: number,
  payment?: { cashAccountId: string; paid: number },
): Promise<string> {
  const id = uuidv7();
  await call(request, "sales/create", {
    id,
    clientId,
    soldOn: SOLD_ON,
    items: [{ name: "Разовое занятие", quantity: 1, unitPrice: rub(price) }],
    payment:
      payment === undefined
        ? null
        : { cash: [{ cashAccountId: payment.cashAccountId, amount: rub(payment.paid) }] },
  });
  return id;
}

/** Баланс клиента [clientId]: итог, долг, аванс в рублях. */
export async function balance(request: APIRequestContext, clientId: string) {
  const ledger = await call(request, "finance/client-ledger", { clientId });
  return {
    ledger,
    rubles: {
      balance: ledger.balance.minorUnits / 100,
      debt: ledger.debt.minorUnits / 100,
      advance: ledger.advance.minorUnits / 100,
    },
  };
}

/** Остаток кассы [cashAccountId] в рублях. */
export async function cashBalance(
  request: APIRequestContext,
  cashAccountId: string,
): Promise<number> {
  const { accounts } = await call(request, "finance/cash-accounts", undefined);
  const account = accounts.find((a) => a.id === cashAccountId);
  if (account === undefined) {
    throw new Error(`Нет кассы ${cashAccountId}`);
  }
  return account.balance.minorUnits / 100;
}

/** Создаёт статью ДДС [name] направления [direction]. */
export async function createArticle(
  request: APIRequestContext,
  name: string,
  direction: "INCOME" | "EXPENSE",
): Promise<string> {
  const id = uuidv7();
  await call(request, "finance/cash-articles/save", { id, name, direction });
  return id;
}

/** Последняя операция клиента [clientId] вида [kind] в его истории. */
export async function lastEntry(
  request: APIRequestContext,
  clientId: string,
  kind: string,
): Promise<string> {
  const { entries } = await call(request, "finance/client-ledger", { clientId });
  const entry = entries.find((e) => e.kind === kind);
  if (entry === undefined) {
    throw new Error(`Нет операции ${kind} у клиента ${clientId}`);
  }
  return entry.id;
}
