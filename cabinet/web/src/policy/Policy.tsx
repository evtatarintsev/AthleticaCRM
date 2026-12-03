import { useCallback } from "react";
import type { CabinetApi } from "../api/cabinetApi";
import type { ClientAppDocumentResponse } from "../api/generated/contracts";
import { useI18n } from "../i18n/context";
import { Failure } from "../ui/Failure";
import { Markdown } from "../ui/Markdown";
import { ScreenHead } from "../ui/ScreenHead";
import { useLoaded } from "../ui/useLoaded";

/**
 * Экран политики обработки персональных данных: текст с сервера через [api], доступен и до входа.
 * [onBack] — вернуться туда, откуда открыт («Ещё» или шаг условий при входе).
 */
export function Policy({ api, onBack }: { api: CabinetApi; onBack: () => void }) {
  const { t } = useI18n();
  const { state, reload } = useLoaded<ClientAppDocumentResponse>(
    useCallback(() => api.call("client-app/privacy-policy"), [api]),
  );
  return (
    <>
      <ScreenHead title={t("policy.title")} onBack={onBack} />
      {state.kind === "loading" && <p className="muted">{t("app.loading")}</p>}
      {state.kind === "failed" && <Failure message={state.message} onRetry={reload} />}
      {state.kind === "ready" && (
        <section className="card">
          <Markdown text={state.value.markdown} />
        </section>
      )}
    </>
  );
}
