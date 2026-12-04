import type { APIRequestContext } from "@playwright/test";
import { anonymous, employee } from "../../support/actors";
import { call, callError } from "../../support/api";
import { expect, scenario } from "../../support/fixtures";
import { stubYookassaPaidPayment } from "../../support/providers";
import { snap } from "../../support/snap";

/** Баланс организации сессии [request] в рублях. */
async function orgBalance(request: APIRequestContext): Promise<number> {
  const { totalAmount } = await call(request, "org-balance/detail", undefined);
  return totalAmount.minorUnits / 100;
}

/**
 * Отправляет на `checkout/yookassa` уведомление об успешной оплате платежа [paymentId] на [rubles] рублей;
 * возвращает HTTP-статус. ЮKassa уведомления не подписывает: сервер проверяет платёж запросом к её API.
 */
async function notify(paymentId: string, rubles: number): Promise<number> {
  const body = JSON.stringify({
    type: "notification",
    event: "payment.succeeded",
    object: {
      id: paymentId,
      status: "succeeded",
      amount: { value: rubles.toFixed(2), currency: "RUB" },
    },
  });
  const gateway = await anonymous();
  const response = await gateway.post("/api/checkout/yookassa", {
    data: body,
    headers: { "Content-Type": "application/json" },
  });
  await gateway.dispose();
  return response.status();
}

scenario(
  "M18 пополнение баланса организации создаёт платёж в ожидании",
  async ({ request, owner }) => {
    const payment = await call(request, "payments/initiate", {
      amount: 150_000,
      description: "Пополнение баланса",
    });
    expect(payment.confirmationUrl).toMatch(/^https:\/\/yookassa\.e2e\.test\/checkout\//);
    expect(await orgBalance(request)).toBe(0);
    snap("платёж", payment);
    snap(
      "нулевая сумма",
      await callError(request, "payments/initiate", { amount: 0, description: "Пополнение" }),
    );
    const cashier = await employee(owner, "Кассир", { permissions: ["CAN_ACCEPT_PAYMENTS"] });
    snap(
      "без права на баланс организации",
      await callError(cashier.api, "payments/initiate", {
        amount: 10_000,
        description: "Пополнение",
      }),
    );
  },
);

scenario("M17 M19 вебхук ЮKassa зачисляет пополнение один раз", async ({ request, owner }) => {
  const payment = await call(request, "payments/initiate", {
    amount: 150_000,
    description: "Пополнение баланса",
  });
  const paymentId = payment.confirmationUrl.split("/").at(-1) ?? "";

  // поддельное уведомление: ЮKassa этот платёж оплаченным не знает
  expect(await notify(paymentId, 1500)).toBe(200);
  expect(await orgBalance(request)).toBe(0);
  await stubYookassaPaidPayment(request, paymentId, 1500);
  expect(await notify(paymentId, 1500)).toBe(200);
  expect(await orgBalance(request)).toBe(1500);
  expect(await notify(paymentId, 1500)).toBe(200);
  expect(await orgBalance(request)).toBe(1500);
  expect(await notify("неизвестный-платёж", 1500)).toBe(200);
  expect(await orgBalance(request)).toBe(1500);

  snap("баланс", await call(request, "org-balance/detail", undefined));
  const me = await call(request, "auth/me", undefined);
  expect(me.orgInfo.balance?.minorUnits).toBe(150_000);
  const cashier = await employee(owner, "Кассир", { permissions: ["CAN_ACCEPT_PAYMENTS"] });
  snap(
    "без права на баланс организации",
    await callError(cashier.api, "org-balance/detail", undefined),
  );
  expect((await call(cashier.api, "auth/me", undefined)).orgInfo.balance).toBeNull();
});
