import { useId, useState } from "react";
import type { ApiClient } from "@/api/client";
import {
  LocalDateSchema,
  type ClientId,
  type LocalDate,
  type MedicalCertificateSchema,
  type MedicalCertificateStateSchema,
  type UploadResponse,
} from "@/api/generated/contracts";
import { uploadFile } from "@/api/upload";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { FormAlert } from "@/forms/FormAlert";
import { useI18n } from "@/i18n/context";
import { cn } from "@/lib/utils";
import { apiErrorMessage } from "@/query/apiErrorMessage";
import { ConfirmDialog } from "@/ui/ConfirmDialog";
import { EditSheet, EditSheetBody } from "@/ui/EditSheet";
import { ClientCardBlock } from "./card/ClientCardBlock";

/** Панель блока справки: «Указать срок» или «Подтвердить» справку на проверке. */
export type MedicalCertificatePanel = "set" | "confirm";

/**
 * Блок «Медицинская справка» карточки клиента [clientId]: состояние, документ, справка на проверке
 * с «Подтвердить»/«Отклонить» и «Указать срок». Открытая панель [panel] управляется снаружи, чтобы
 * её открывала и строка «Требует внимания»; после изменения вызывается [onChanged].
 */
export function MedicalCertificateSection({
  api,
  clientId,
  certificate,
  editable,
  panel,
  onPanelChange,
  onChanged,
}: {
  readonly api: ApiClient;
  readonly clientId: ClientId;
  readonly certificate: MedicalCertificateSchema;
  readonly editable: boolean;
  readonly panel: MedicalCertificatePanel | null;
  readonly onPanelChange: (panel: MedicalCertificatePanel | null) => void;
  readonly onChanged: () => Promise<void>;
}) {
  const { t } = useI18n();
  const [rejecting, setRejecting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const pending = certificate.pendingDocument;
  const close = (open: boolean) => {
    if (!open) {
      onPanelChange(null);
    }
  };

  const reject = async () => {
    const result = await api.call("clients/medical-certificate/reject", { clientId });
    if (!result.ok) {
      setError(apiErrorMessage(t, result.error));
      return;
    }
    setRejecting(false);
    await onChanged();
  };

  return (
    <ClientCardBlock
      title={t("medicalCertificate.title")}
      count={null}
      actions={
        editable && (
          <Button
            size="sm"
            variant="link"
            onClick={() => {
              onPanelChange("set");
            }}
          >
            {t("medicalCertificate.setTerm")}
          </Button>
        )
      }
    >
      <div className="space-y-3 px-4 py-3 text-sm">
        {error !== null && <FormAlert message={error} />}
        <CertificateState state={certificate.state} />
        {certificate.document !== null && <FileLink file={certificate.document} />}
        {pending !== null && (
          <div className="space-y-2 rounded-lg border border-dashed p-3">
            <div className="flex flex-wrap items-center gap-2">
              <span className="rounded-md bg-sky-100 px-2 py-0.5 text-xs font-medium text-sky-900 dark:bg-sky-950 dark:text-sky-200">
                {t("medicalCertificate.pending")}
              </span>
              <FileLink file={pending} />
            </div>
            {editable && (
              <div className="flex gap-2">
                <Button
                  size="sm"
                  onClick={() => {
                    onPanelChange("confirm");
                  }}
                >
                  {t("medicalCertificate.confirm")}
                </Button>
                <Button
                  size="sm"
                  variant="outline"
                  onClick={() => {
                    setRejecting(true);
                  }}
                >
                  {t("medicalCertificate.reject")}
                </Button>
              </div>
            )}
          </div>
        )}
      </div>
      <EditSheet
        open={panel === "set"}
        onOpenChange={close}
        title={t("medicalCertificate.setTerm")}
      >
        {panel === "set" && (
          <TermForm
            api={api}
            clientId={clientId}
            certificate={certificate}
            mode="set"
            onDone={async () => {
              onPanelChange(null);
              await onChanged();
            }}
          />
        )}
      </EditSheet>
      <EditSheet
        open={panel === "confirm" && pending !== null}
        onOpenChange={close}
        title={t("medicalCertificate.confirmTitle")}
      >
        {panel === "confirm" && pending !== null && (
          <TermForm
            api={api}
            clientId={clientId}
            certificate={certificate}
            mode="confirm"
            onDone={async () => {
              onPanelChange(null);
              await onChanged();
            }}
          />
        )}
      </EditSheet>
      <ConfirmDialog
        open={rejecting}
        onOpenChange={setRejecting}
        title={t("medicalCertificate.rejectTitle")}
        description={t("medicalCertificate.rejectMessage")}
        confirmLabel={t("medicalCertificate.reject")}
        onConfirm={reject}
      />
    </ClientCardBlock>
  );
}

/** Состояние справки [state]: текст или метка «скоро закончится» жёлтым, «просрочена» красным. */
function CertificateState({ state }: { readonly state: MedicalCertificateStateSchema }) {
  const { t, format } = useI18n();
  switch (state.type) {
    case "missing":
      return <p className="text-muted-foreground">{t("medicalCertificate.missing")}</p>;
    case "valid":
      return (
        <p>
          <span
            className={cn(
              state.expiringSoon &&
                "rounded-md bg-amber-100 px-2 py-0.5 font-medium text-amber-900 dark:bg-amber-950 dark:text-amber-200",
            )}
          >
            {t("medicalCertificate.validUntil", { date: format.numericDate(state.until) })}
          </span>
        </p>
      );
    case "expired":
      return (
        <p>
          <span className="rounded-md bg-red-100 px-2 py-0.5 font-medium text-red-800 dark:bg-red-950 dark:text-red-300">
            {t("medicalCertificate.expiredSince", { date: format.numericDate(state.until) })}
          </span>
        </p>
      );
  }
}

/** Ссылка на файл [file] по подписанному адресу в новой вкладке. */
function FileLink({ file }: { readonly file: UploadResponse }) {
  return (
    <a
      href={file.url}
      target="_blank"
      rel="noreferrer"
      className="break-all text-primary underline-offset-4 hover:underline"
    >
      {file.originalName}
    </a>
  );
}

/**
 * Форма срока справки: обязательная дата «Действительна до»; в режиме [mode] `set` — ещё необязательный
 * файл и «Снять справку», в режиме `confirm` — подтверждение файла на проверке. Предупреждает, что
 * прежний документ справки будет удалён, если он есть и заменяется.
 */
function TermForm({
  api,
  clientId,
  certificate,
  mode,
  onDone,
}: {
  readonly api: ApiClient;
  readonly clientId: ClientId;
  readonly certificate: MedicalCertificateSchema;
  readonly mode: MedicalCertificatePanel;
  readonly onDone: () => Promise<void>;
}) {
  const { t } = useI18n();
  const id = useId();
  const [date, setDate] = useState(
    certificate.state.type === "missing" || mode === "confirm" ? "" : certificate.state.until,
  );
  const [file, setFile] = useState<File | null>(null);
  const [submitted, setSubmitted] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [clearing, setClearing] = useState(false);
  const parsed = LocalDateSchema.safeParse(date);
  const replaces = certificate.document !== null && (mode === "confirm" || file !== null);

  const save = async () => {
    setSubmitted(true);
    if (!parsed.success) {
      return;
    }
    setSaving(true);
    setError(null);
    const result = await submit(parsed.data);
    setSaving(false);
    if (result !== null) {
      setError(result);
      return;
    }
    await onDone();
  };

  const submit = async (validUntil: LocalDate): Promise<string | null> => {
    if (mode === "confirm") {
      const confirmed = await api.call("clients/medical-certificate/confirm", {
        clientId,
        validUntil,
      });
      return confirmed.ok ? null : apiErrorMessage(t, confirmed.error);
    }
    const uploaded = file === null ? null : await uploadFile(api, file);
    if (uploaded !== null && !uploaded.ok) {
      return apiErrorMessage(t, uploaded.error);
    }
    const set = await api.call("clients/medical-certificate/set", {
      clientId,
      validUntil,
      uploadId: uploaded?.value.id ?? null,
    });
    return set.ok ? null : apiErrorMessage(t, set.error);
  };

  const clear = async () => {
    const result = await api.call("clients/medical-certificate/clear", { clientId });
    if (!result.ok) {
      setError(apiErrorMessage(t, result.error));
      return;
    }
    setClearing(false);
    await onDone();
  };

  const invalid = submitted && !parsed.success;
  return (
    <EditSheetBody>
      {error !== null && <FormAlert message={error} />}
      <div className="space-y-1.5">
        <Label htmlFor={`${id}-date`}>{t("medicalCertificate.validUntilField")}</Label>
        <Input
          id={`${id}-date`}
          type="date"
          required
          aria-invalid={invalid}
          aria-describedby={invalid ? `${id}-date-error` : undefined}
          value={date}
          onChange={(event) => {
            setDate(event.target.value);
          }}
        />
        {invalid && (
          <p id={`${id}-date-error`} className="text-sm text-destructive">
            {t("medicalCertificate.dateRequired")}
          </p>
        )}
      </div>
      {mode === "set" && (
        <div className="space-y-1.5">
          <Label htmlFor={`${id}-file`}>{t("medicalCertificate.file")}</Label>
          <Input
            id={`${id}-file`}
            type="file"
            onChange={(event) => {
              setFile(event.target.files?.item(0) ?? null);
            }}
          />
        </div>
      )}
      {replaces && (
        <p className="text-sm text-amber-900 dark:text-amber-200">
          {t("medicalCertificate.replaceWarning")}
        </p>
      )}
      <div className="flex flex-wrap gap-2">
        <Button
          type="button"
          disabled={saving}
          aria-busy={saving}
          onClick={() => {
            void save();
          }}
        >
          {t("action.save")}
        </Button>
        {mode === "set" && certificate.state.type !== "missing" && (
          <Button
            type="button"
            variant="outline"
            onClick={() => {
              setClearing(true);
            }}
          >
            {t("medicalCertificate.clear")}
          </Button>
        )}
      </div>
      <ConfirmDialog
        open={clearing}
        onOpenChange={setClearing}
        title={t("medicalCertificate.clearTitle")}
        description={t("medicalCertificate.clearMessage")}
        confirmLabel={t("medicalCertificate.clear")}
        onConfirm={clear}
      />
    </EditSheetBody>
  );
}
