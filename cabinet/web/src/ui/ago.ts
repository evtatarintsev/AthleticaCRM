import type { Instant } from "../api/generated/contracts";

/** Шаги относительного времени: до [below] секунд считаем в [unit] по [size] секунд. */
const AGO_STEPS: readonly {
  readonly below: number;
  readonly size: number;
  readonly unit: Intl.RelativeTimeFormatUnit;
}[] = [
  { below: 60, size: Number.POSITIVE_INFINITY, unit: "second" },
  { below: 3_600, size: 60, unit: "minute" },
  { below: 86_400, size: 3_600, unit: "hour" },
  { below: 604_800, size: 86_400, unit: "day" },
];

/**
 * Сколько прошло от [instant] до [now] на языке [locale]: «сейчас», «2 минуты назад», «вчера»;
 * старше недели — дата. Копия `format.ago` из CRM (`crm/web/src/i18n/format.ts`).
 */
export function ago(instant: Instant, now: Date, locale: string): string {
  const at = new Date(instant);
  const seconds = Math.max(0, Math.floor((now.getTime() - at.getTime()) / 1000));
  const step = AGO_STEPS.find((s) => seconds < s.below);
  return step === undefined
    ? new Intl.DateTimeFormat(locale, { dateStyle: "medium" }).format(at)
    : new Intl.RelativeTimeFormat(locale, { numeric: "auto" }).format(
        -Math.floor(seconds / step.size),
        step.unit,
      );
}
