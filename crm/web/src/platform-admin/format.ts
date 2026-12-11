import { OrgIdSchema, type Currency } from "../api/generated/admin-contracts";

/** Суммы приходят в минорных единицах строкой для точного отображения. */
export function formatMoney(minor: string, currency: Currency): string {
  const cents = BigInt(minor);
  const absolute = cents < 0n ? -cents : cents;
  const whole = (absolute / 100n).toLocaleString("ru-RU");
  return `${cents < 0n ? "−" : ""}${whole},${(absolute % 100n).toString().padStart(2, "0")} ${currency}`;
}

export function optionalOrgId(value: FormDataEntryValue | null) {
  return value === "" || value === null
    ? ({ success: true, data: undefined } as const)
    : OrgIdSchema.safeParse(value);
}
