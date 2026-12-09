import { useEffect, useEffectEvent, useState, type SyntheticEvent } from "react";
import type { CabinetApi } from "../api/cabinetApi";
import { errorText } from "../api/errorText";
import { useI18n } from "../i18n/context";
import { Policy } from "../policy/Policy";

/** Как часто экран звонка спрашивает сервер о входе. */
const POLL_MS = 2_500;

/**
 * Начатое подтверждение номера [phone]: [termsVersion] — текущая версия условий, [retryAt] — когда можно
 * запросить новый код или звонок, [callPhone] — номер для звонка (`null` — код в Telegram), [callSecret] — секрет
 * попытки звонка: сервер входит по звонку только с ним.
 */
interface Verification {
  readonly phone: string;
  readonly termsVersion: string;
  readonly retryAt: number;
  readonly callPhone: string | null;
  readonly callSecret: string | null;
}

/** Шаг входа: номер, ввод кода, ожидание звонка или принятие условий перед повтором входа. */
type Step =
  { readonly kind: "phone" } | ({ readonly kind: "code" | "call" | "terms" } & Verification);

/**
 * Вход в кабинет по номеру через [api]: подтверждением звонком (основной способ) или кодом в Telegram.
 * Экран звонка показывает номер ссылкой `tel:` и спрашивает сервер о входе раз в [POLL_MS], пока звонка нет.
 * Условия показываются, только если сервер ответил `CLIENT_APP_TERMS_REQUIRED`: тогда вход повторяется
 * с принятой версией; по ссылке с шага условий открывается политика обработки данных. [onSignedIn] — сеанс открыт.
 */
export function SignIn({ api, onSignedIn }: { api: CabinetApi; onSignedIn: () => void }) {
  const { t } = useI18n();
  const [step, setStep] = useState<Step>({ kind: "phone" });
  const [phone, setPhone] = useState("");
  const [code, setCode] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [waiting, setWaiting] = useState(false);
  const [policy, setPolicy] = useState(false);

  /** Запрашивает код в Telegram на номер [target]. */
  async function requestCode(target: string) {
    setBusy(true);
    setError(null);
    const result = await api.call("client-app/auth/request-code", { phone: target });
    setBusy(false);
    if (!result.ok) {
      setError(errorText(result.error, t));
      return;
    }
    if (!result.value.sent) {
      setError(t("signIn.retryIn", { time: duration(result.value.retryAfterSeconds) }));
      return;
    }
    setCode("");
    setStep({
      kind: "code",
      phone: target,
      termsVersion: result.value.termsVersion,
      retryAt: Date.now() + result.value.retryAfterSeconds * 1000,
      callPhone: null,
      callSecret: null,
    });
  }

  /** Запрашивает звонок для номера [target]; лимит частоты — ошибка с временем до повтора. */
  async function requestCall(target: string) {
    setBusy(true);
    setError(null);
    const result = await api.call("client-app/auth/request-call", { phone: target });
    setBusy(false);
    if (!result.ok) {
      setError(errorText(result.error, t));
      return;
    }
    const { callPhone, callSecret, retryAfterSeconds, termsVersion } = result.value;
    if (callPhone === null) {
      setError(t("signIn.retryIn", { time: duration(retryAfterSeconds) }));
      return;
    }
    setWaiting(true);
    setStep({
      kind: "call",
      phone: target,
      termsVersion,
      retryAt: Date.now() + retryAfterSeconds * 1000,
      callPhone,
      callSecret,
    });
  }

  /**
   * Входит номером шага [current] — с кодом формы или по звонку; [acceptedTermsVersion] — принятая версия
   * условий. Пока звонка нет, [quiet] — повторный опрос без ошибки на экране.
   */
  async function login(current: Verification, acceptedTermsVersion: string | null, quiet: boolean) {
    if (!quiet) {
      setBusy(true);
      setError(null);
    }
    const byCall = current.callPhone !== null;
    const result = await api.call("client-app/auth/login", {
      phone: current.phone,
      code: byCall ? null : code,
      callSecret: current.callSecret,
      acceptedTermsVersion,
    });
    setBusy(false);
    if (result.ok) {
      onSignedIn();
      return;
    }
    const errorCode = result.error.kind === "business" ? result.error.code : null;
    if (errorCode === "CLIENT_APP_TERMS_REQUIRED") {
      setWaiting(false);
      setStep({ ...current, kind: "terms" });
      return;
    }
    if (
      byCall &&
      (errorCode === "CLIENT_APP_CALL_PENDING" || result.error.kind === "unavailable")
    ) {
      setWaiting(true);
      setStep({ ...current, kind: "call" });
      return;
    }
    setWaiting(false);
    if (errorCode !== null) {
      setStep({ ...current, kind: byCall ? "call" : "code" });
    }
    setError(
      byCall && errorCode === "CLIENT_APP_CODE_EXPIRED"
        ? t("signIn.callExpired")
        : errorText(result.error, t),
    );
  }

  const poll = useEffectEvent((current: Verification) => {
    void login(current, null, true);
  });

  useEffect(() => {
    if (step.kind !== "call" || !waiting) {
      return;
    }
    const timer = window.setTimeout(() => {
      poll(step);
    }, POLL_MS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [step, waiting]);

  /** Обработчик формы: действие [action] без перезагрузки страницы. */
  function submit(event: SyntheticEvent, action: () => Promise<void>) {
    event.preventDefault();
    void action();
  }

  /** Возврат к вводу номера. */
  const changePhone = (
    <button
      type="button"
      className="link"
      onClick={() => {
        setError(null);
        setWaiting(false);
        setStep({ kind: "phone" });
      }}
    >
      {t("signIn.changePhone")}
    </button>
  );

  switch (step.kind) {
    case "phone":
      return (
        <form
          className="screen"
          onSubmit={(event) => {
            submit(event, () => requestCall(phone));
          }}
        >
          <p className="brand">
            <span aria-hidden="true" />
            {t("app.brand")}
          </p>
          <h1 className="title">{t("signIn.phoneTitle")}</h1>
          <p className="lead">{t("signIn.phoneHint")}</p>
          <label>
            {t("signIn.phoneLabel")}
            <input
              type="tel"
              autoComplete="tel"
              required
              value={phone}
              onChange={(event) => {
                setPhone(event.target.value);
              }}
            />
          </label>
          {error !== null && <p role="alert">{error}</p>}
          <button type="submit" disabled={busy}>
            {t("signIn.byCall")}
          </button>
          <button
            type="button"
            className="secondary"
            disabled={busy || phone.trim() === ""}
            onClick={() => void requestCode(phone)}
          >
            {t("signIn.byTelegram")}
          </button>
        </form>
      );
    case "code":
      return (
        <form
          className="screen"
          onSubmit={(event) => {
            submit(event, () => login(step, null, false));
          }}
        >
          <h1 className="title">{t("signIn.codeTitle")}</h1>
          <p className="lead">{t("signIn.codeSent", { phone: step.phone })}</p>
          <label>
            {t("signIn.codeLabel")}
            <input
              inputMode="numeric"
              autoComplete="one-time-code"
              maxLength={6}
              required
              value={code}
              onChange={(event) => {
                setCode(event.target.value);
              }}
            />
          </label>
          {error !== null && <p role="alert">{error}</p>}
          <button type="submit" disabled={busy}>
            {t("signIn.login")}
          </button>
          <Retry
            retryAt={step.retryAt}
            busy={busy}
            actions={[
              { label: t("signIn.resend"), run: () => void requestCode(step.phone) },
              { label: t("signIn.byCall"), run: () => void requestCall(step.phone) },
            ]}
          />
          {changePhone}
        </form>
      );
    case "call":
      return (
        <div className="screen">
          <h1 className="title">{t("signIn.callTitle")}</h1>
          <p className="lead">
            {t("signIn.callHint", { phone: formatPhone(phoneDigits(step.phone)) })}
          </p>
          <p>
            <a className="call-phone" href={`tel:+${step.callPhone ?? ""}`}>
              {formatPhone(step.callPhone ?? "")}
            </a>
          </p>
          {waiting && <p className="muted">{t("signIn.callWaiting")}</p>}
          {error !== null && <p role="alert">{error}</p>}
          <Retry
            retryAt={step.retryAt}
            busy={busy}
            actions={[
              { label: t("signIn.callAgain"), run: () => void requestCall(step.phone) },
              { label: t("signIn.byTelegram"), run: () => void requestCode(step.phone) },
            ]}
          />
          {changePhone}
        </div>
      );
    case "terms":
      if (policy) {
        return (
          <Policy
            api={api}
            onBack={() => {
              setPolicy(false);
            }}
          />
        );
      }
      return (
        <form
          className="screen"
          onSubmit={(event) => {
            submit(event, () => login(step, step.termsVersion, false));
          }}
        >
          <h1 className="title">{t("signIn.termsTitle")}</h1>
          <p className="lead">
            {t("signIn.termsText")}{" "}
            <button
              type="button"
              className="inline-link"
              onClick={() => {
                setPolicy(true);
              }}
            >
              {t("signIn.termsPolicy")}
            </button>
          </p>
          {error !== null && <p role="alert">{error}</p>}
          <button type="submit" disabled={busy}>
            {t("signIn.termsAccept")}
          </button>
        </form>
      );
  }
}

/** Время `м:сс` из [seconds]. */
function duration(seconds: number): string {
  return `${String(Math.floor(seconds / 60))}:${String(seconds % 60).padStart(2, "0")}`;
}

/** Цифры номера [raw] по правилу сервера: российский номер из 11 цифр с ведущей `8` — с ведущей `7`. */
function phoneDigits(raw: string): string {
  const digits = raw.replace(/\D/g, "");
  return digits.length === 11 && digits.startsWith("8") ? `7${digits.slice(1)}` : digits;
}

/** Номер из цифр [digits] с кодом страны для показа: `+7 800 500-82-75`; другой формат — `+` и цифры. */
function formatPhone(digits: string): string {
  const match = /^7(\d{3})(\d{3})(\d{2})(\d{2})$/.exec(digits);
  return match === null
    ? `+${digits}`
    : `+7 ${match[1] ?? ""} ${match[2] ?? ""}-${match[3] ?? ""}-${match[4] ?? ""}`;
}

/**
 * Повторный запрос: отсчёт до [retryAt], затем кнопки [actions] — повтор этим же способом и переход
 * к другому. Переход к условиям и обратно не сбрасывает отсчёт.
 */
function Retry({
  retryAt,
  busy,
  actions,
}: {
  retryAt: number;
  busy: boolean;
  actions: readonly { readonly label: string; readonly run: () => void }[];
}) {
  const { t } = useI18n();
  const [now, setNow] = useState(() => Date.now());
  const left = Math.max(0, Math.ceil((retryAt - now) / 1000));

  useEffect(() => {
    if (left === 0) {
      return;
    }
    const timer = window.setInterval(() => {
      setNow(Date.now());
    }, 1000);
    return () => {
      window.clearInterval(timer);
    };
  }, [left]);

  if (left > 0) {
    return <p className="muted">{t("signIn.retryIn", { time: duration(left) })}</p>;
  }
  return (
    <div className="row">
      {actions.map((action) => (
        <button
          key={action.label}
          type="button"
          className="secondary"
          disabled={busy}
          onClick={action.run}
        >
          {action.label}
        </button>
      ))}
    </div>
  );
}
