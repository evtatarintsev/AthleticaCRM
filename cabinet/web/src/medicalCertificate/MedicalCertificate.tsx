import { useCallback, useState } from "react";
import type { CabinetApi } from "../api/cabinetApi";
import { errorText } from "../api/errorText";
import type {
  ClientAppMedicalCertificateResponse,
  ClientAppProfileSchema,
  MedicalCertificateStateSchema,
} from "../api/generated/contracts";
import { useI18n } from "../i18n/context";
import { Failure } from "../ui/Failure";
import { useLoaded } from "../ui/useLoaded";

/** Наибольший размер файла справки, как на сервере: 10 МБ. */
const MAX_BYTES = 10 * 1024 * 1024;

/**
 * Блок медицинской справки профиля [profile] на главной: состояние и дата, скачивание документа,
 * пометка «на проверке» и загрузка фото или PDF новой справки. Организация без справок — блок скрыт.
 */
export function MedicalCertificateBlock({
  api,
  profile,
}: {
  api: CabinetApi;
  profile: ClientAppProfileSchema;
}) {
  const { t } = useI18n();
  const { orgId, clientId } = profile;
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const { state, reload } = useLoaded<ClientAppMedicalCertificateResponse>(
    useCallback(
      () => api.call("client-app/medical-certificate", { orgId, clientId }),
      [api, orgId, clientId],
    ),
  );

  /** Отправляет файл [file] на проверку; больше 10 МБ — ошибка без запроса. */
  async function upload(file: File) {
    setError(null);
    if (file.size > MAX_BYTES) {
      setError(t("certificate.tooLarge"));
      return;
    }
    const form = new FormData();
    form.set("orgId", orgId);
    form.set("clientId", clientId);
    form.set("file", file, file.name);
    setBusy(true);
    const result = await api.call("client-app/medical-certificate/upload", form);
    setBusy(false);
    if (result.ok) {
      reload();
    } else {
      setError(errorText(result.error, t));
    }
  }

  switch (state.kind) {
    case "loading":
      return <p className="muted">{t("app.loading")}</p>;
    case "failed":
      return <Failure message={state.message} onRetry={reload} />;
    case "ready":
      break;
  }
  const certificate = state.value.certificate;
  if (certificate === null) {
    return null;
  }
  return (
    <section className="card">
      <h2>{t("certificate.title")}</h2>
      <CertificateState state={certificate.state} />
      {certificate.document !== null && (
        <a href={certificate.document.url} target="_blank" rel="noreferrer" download>
          {t("certificate.download")}
        </a>
      )}
      {certificate.pendingDocument !== null && <p className="muted">{t("certificate.pending")}</p>}
      <label className="upload">
        <span>{busy ? t("certificate.uploading") : t("certificate.upload")}</span>
        <input
          type="file"
          accept="image/*,application/pdf"
          disabled={busy}
          className="visually-hidden"
          onChange={(event) => {
            const file = event.target.files?.[0] ?? null;
            event.target.value = "";
            if (file !== null) {
              void upload(file);
            }
          }}
        />
      </label>
      {error !== null && <p role="alert">{error}</p>}
    </section>
  );
}

/** Состояние справки [state] с датой; дата — день без времени, поэтому в UTC. */
function CertificateState({ state }: { state: MedicalCertificateStateSchema }) {
  const { t, locale } = useI18n();
  const dates = new Intl.DateTimeFormat(locale, {
    day: "numeric",
    month: "long",
    year: "numeric",
    timeZone: "UTC",
  });
  switch (state.type) {
    case "missing":
      return <p className="muted">{t("certificate.missing")}</p>;
    case "valid":
      return (
        <p>
          {t("certificate.validUntil", { date: dates.format(new Date(state.until)) })}
          {state.expiringSoon && (
            <>
              <br />
              <span className="warning">{t("certificate.expiringSoon")}</span>
            </>
          )}
        </p>
      );
    case "expired":
      return (
        <p className="warning">
          {t("certificate.expiredSince", { date: dates.format(new Date(state.until)) })}
        </p>
      );
  }
}
