import type { CabinetApi } from "../api/cabinetApi";
import type { ClientAppBalanceResponse, ClientAppProfileSchema } from "../api/generated/contracts";
import { BalanceCard, BalanceHistory } from "../balance/Balance";
import { useI18n } from "../i18n/context";
import { MembershipCards } from "../memberships/Memberships";
import { Failure } from "../ui/Failure";
import type { Loaded } from "../ui/useLoaded";

/**
 * Раздел «Абонемент и оплата» профиля [profile]: баланс или долг из уже загруженного [balance],
 * абонементы через [api] и история движений баланса. Кнопок оплаты и продления нет.
 */
export function Payments({
  api,
  profile,
  balance,
  onRetry,
}: {
  api: CabinetApi;
  profile: ClientAppProfileSchema;
  balance: Loaded<ClientAppBalanceResponse>;
  onRetry: () => void;
}) {
  const { t } = useI18n();
  return (
    <>
      <h1>{t("payments.title")}</h1>
      {balance.kind === "loading" && <p className="muted">{t("app.loading")}</p>}
      {balance.kind === "failed" && <Failure message={balance.message} onRetry={onRetry} />}
      {balance.kind === "ready" && <BalanceCard balance={balance.value} />}
      <MembershipCards api={api} profile={profile} />
      {balance.kind === "ready" && <BalanceHistory balance={balance.value} />}
    </>
  );
}
