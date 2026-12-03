import type {
  ClientAppBalanceEntrySchema,
  ClientAppBalanceResponse,
} from "../api/generated/contracts";
import { useI18n } from "../i18n/context";
import { Failure } from "../ui/Failure";
import { formatMoney } from "../ui/money";
import type { Loaded } from "../ui/useLoaded";

/** Баланс [balance] отрицательный — у клиента долг. */
function inDebt(balance: ClientAppBalanceResponse) {
  return balance.balance.minorUnits < 0;
}

/** Нет ни движений, ни неоплаченных занятий, ни ненулевого баланса — карточке на главной нечего показать. */
function isEmpty(balance: ClientAppBalanceResponse) {
  return (
    balance.balance.minorUnits === 0 && balance.unpaidSessions === 0 && balance.entries.length === 0
  );
}

/**
 * Карточка баланса на главной по уже загруженному [state]: сумма, долг красным, «Подробнее».
 * Без данных скрыта. [onOpen] — открыть «Абонемент и оплата».
 */
export function BalanceTile({
  state,
  onRetry,
  onOpen,
}: {
  state: Loaded<ClientAppBalanceResponse>;
  onRetry: () => void;
  onOpen: () => void;
}) {
  const { t, locale } = useI18n();
  switch (state.kind) {
    case "loading":
      return <p className="muted">{t("app.loading")}</p>;
    case "failed":
      return <Failure message={state.message} onRetry={onRetry} />;
    case "ready":
      break;
  }
  const balance = state.value;
  if (isEmpty(balance)) {
    return null;
  }
  return (
    <button type="button" className="card" onClick={onOpen}>
      <span className="muted">{t("balance.title")}</span>
      <span className={`stat${inDebt(balance) ? " debt" : ""}`}>
        {formatMoney(balance.balance, locale)}
      </span>
      <span className="more-link">{t("balance.details")}</span>
    </button>
  );
}

/** Карточка баланса в «Абонемент и оплата»: сумма или долг, неоплаченные занятия с подсказкой. */
export function BalanceCard({ balance }: { balance: ClientAppBalanceResponse }) {
  const { t, locale } = useI18n();
  const debt = inDebt(balance);
  return (
    <section className="card">
      <div className="split">
        <h2 className="muted">{t("balance.title")}</h2>
        {debt && <span className="tag danger">{t("balance.debt")}</span>}
      </div>
      <p className={`amount${debt ? " debt" : ""}`}>{formatMoney(balance.balance, locale)}</p>
      {balance.unpaidSessions > 0 && (
        <p className="muted">
          {t("balance.unpaid", { count: balance.unpaidSessions })}. {t("balance.unpaidHint")}
        </p>
      )}
    </section>
  );
}

/**
 * История движений баланса [balance] с типом операции и датой. Дата операции — день без времени,
 * поэтому форматируется в UTC: иначе западнее UTC она сдвинулась бы на день.
 */
export function BalanceHistory({ balance }: { balance: ClientAppBalanceResponse }) {
  const { t, locale } = useI18n();
  const dates = new Intl.DateTimeFormat(locale, {
    day: "numeric",
    month: "long",
    year: "numeric",
    timeZone: "UTC",
  });
  return (
    <>
      <h2 className="section-title">{t("balance.history")}</h2>
      {balance.entries.length === 0 ? (
        <p className="card muted">{t("balance.empty")}</p>
      ) : (
        <ul className="list">
          {balance.entries.map((it) => (
            <li key={it.id} className="entry">
              <span>
                <span>{t(entryKey(it))}</span>
                <span className="muted">{dates.format(new Date(it.occurredOn))}</span>
              </span>
              <strong className={it.amount.minorUnits > 0 ? "credit" : undefined}>
                {formatMoney(it.amount, locale, true)}
              </strong>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

/** Ключ словаря с типом операции [entry] понятными словами; корректировка — по знаку суммы. */
function entryKey(entry: ClientAppBalanceEntrySchema) {
  switch (entry.kind) {
    case "SALE":
      return "balance.kind.sale";
    case "SALE_RETURN":
      return "balance.kind.saleReturn";
    case "PAYMENT":
      return "balance.kind.payment";
    case "PAYOUT":
      return "balance.kind.payout";
    case "ADJUSTMENT":
      return entry.amount.minorUnits < 0 ? "balance.kind.debit" : "balance.kind.credit";
    case "INCOME":
      return "balance.kind.income";
    case "EXPENSE":
      return "balance.kind.expense";
    case "TRANSFER":
      return "balance.kind.transfer";
    case "OPENING":
      return "balance.kind.opening";
    case "REVERSAL":
      return "balance.kind.reversal";
  }
}
