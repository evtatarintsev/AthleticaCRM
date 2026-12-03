import { useCallback, useState, type ReactNode } from "react";
import type { CabinetApi } from "../api/cabinetApi";
import type { ApiResult } from "../api/client";
import { errorText } from "../api/errorText";
import type { ClientAppSessionSchema, ClientAppSessionsResponse } from "../api/generated/contracts";
import { useI18n } from "../i18n/context";
import { ago } from "../ui/ago";
import { Failure } from "../ui/Failure";
import { CloseIcon, PlatformIcon } from "../ui/icons";
import { ScreenHead } from "../ui/ScreenHead";
import { useLoaded } from "../ui/useLoaded";

/** Браузер и система сеанса [session]: «Safari · iOS»; `null` — не распознаны. */
function deviceName(session: ClientAppSessionSchema): string | null {
  const name = [session.browser, session.os].filter((it) => it !== null).join(" · ");
  return name === "" ? null : name;
}

/** Строка сеанса [session] с подписью [detail] и необязательной кнопкой [action] справа. */
function Device({
  session,
  detail,
  action,
}: {
  session: ClientAppSessionSchema;
  detail: string;
  action?: ReactNode;
}) {
  const { t } = useI18n();
  return (
    <li className="device">
      <span className="ri">
        <PlatformIcon platform={session.platform} />
      </span>
      <span>
        {deviceName(session) ?? t("devices.unknown")}
        {detail !== "" && <span className="muted">{detail}</span>}
      </span>
      {action}
    </li>
  );
}

/**
 * Экран «Устройства и вход» как «Безопасность» в CRM: это устройство, завершение всех других сеансов
 * с подтверждением, активные сеансы с крестиком без подтверждения, номер входа и удаление аккаунта.
 * [onBack] — вернуться в «Ещё»; [onSignedOut] — аккаунт удалён, нужно показать вход.
 */
export function Devices({
  api,
  onBack,
  onSignedOut,
}: {
  api: CabinetApi;
  onBack: () => void;
  onSignedOut: () => void;
}) {
  const { t, locale } = useI18n();
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [confirm, setConfirm] = useState<"others" | "delete" | null>(null);
  const { state, reload } = useLoaded<ClientAppSessionsResponse>(
    useCallback(() => api.call("client-app/sessions"), [api]),
  );

  /** Выполняет действие [action]; при успехе вызывает [onDone], иначе показывает ошибку. */
  async function run(action: () => Promise<ApiResult<undefined>>, onDone: () => void) {
    setBusy(true);
    setError(null);
    const result = await action();
    setBusy(false);
    setConfirm(null);
    if (result.ok) {
      onDone();
    } else {
      setError(errorText(result.error, t));
    }
  }

  const head = <ScreenHead title={t("devices.title")} onBack={onBack} />;
  switch (state.kind) {
    case "loading":
      return (
        <>
          {head}
          <p className="muted">{t("app.loading")}</p>
        </>
      );
    case "failed":
      return (
        <>
          {head}
          <Failure message={state.message} onRetry={reload} />
        </>
      );
    case "ready":
      break;
  }
  const now = new Date();
  const current = state.value.sessions.filter((it) => it.current);
  const others = state.value.sessions.filter((it) => !it.current);
  return (
    <>
      {head}
      <section className="card">
        <h2 className="muted">{t("devices.current")}</h2>
        <ul className="plain">
          {current.map((it) => (
            <Device key={it.id} session={it} detail={it.ip ?? ""} />
          ))}
        </ul>
        {others.length === 0 ? (
          <p className="muted">{t("devices.noOthers")}</p>
        ) : confirm === "others" ? (
          <div className="confirm" role="group" aria-label={t("devices.terminateOthers")}>
            <p>{t("devices.terminateOthersQuestion")}</p>
            <div className="row">
              <button
                type="button"
                className="destructive"
                disabled={busy}
                onClick={() =>
                  void run(() => api.call("client-app/sessions/terminate-others"), reload)
                }
              >
                {t("devices.terminateOthersConfirm")}
              </button>
              <button
                type="button"
                className="secondary"
                disabled={busy}
                onClick={() => {
                  setConfirm(null);
                }}
              >
                {t("devices.cancel")}
              </button>
            </div>
          </div>
        ) : (
          <>
            <button
              type="button"
              className="danger-pill"
              disabled={busy}
              onClick={() => {
                setConfirm("others");
              }}
            >
              {t("devices.terminateOthers")}
            </button>
            <p className="muted">{t("devices.terminateOthersHint")}</p>
          </>
        )}
      </section>
      {others.length > 0 && (
        <section className="card">
          <h2 className="muted">{t("devices.active")}</h2>
          <ul className="plain">
            {others.map((it) => (
              <Device
                key={it.id}
                session={it}
                detail={[it.ip, ago(it.lastSeenAt, now, locale)]
                  .filter((part) => part !== null)
                  .join(" · ")}
                action={
                  <button
                    type="button"
                    className="icon-only"
                    disabled={busy}
                    aria-label={t("devices.terminateNamed", {
                      name: deviceName(it) ?? t("devices.unknown"),
                    })}
                    onClick={() =>
                      void run(
                        () => api.call("client-app/sessions/terminate", { sessionId: it.id }),
                        reload,
                      )
                    }
                  >
                    <CloseIcon />
                  </button>
                }
              />
            ))}
          </ul>
        </section>
      )}
      <p className="muted">{t("devices.phone", { phone: state.value.phone })}</p>
      {confirm === "delete" ? (
        <div className="card confirm" role="group" aria-label={t("devices.delete")}>
          <p>{t("devices.deleteWarning")}</p>
          <div className="row">
            <button
              type="button"
              className="destructive"
              disabled={busy}
              onClick={() => void run(() => api.call("client-app/account/delete"), onSignedOut)}
            >
              {t("devices.deleteConfirm")}
            </button>
            <button
              type="button"
              className="secondary"
              disabled={busy}
              onClick={() => {
                setConfirm(null);
              }}
            >
              {t("devices.cancel")}
            </button>
          </div>
        </div>
      ) : (
        <button
          type="button"
          className="link danger-link"
          onClick={() => {
            setConfirm("delete");
          }}
        >
          {t("devices.delete")}
        </button>
      )}
      {error !== null && <p role="alert">{error}</p>}
    </>
  );
}
