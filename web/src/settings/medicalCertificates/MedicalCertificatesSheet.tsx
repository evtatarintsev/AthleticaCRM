import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useId, useState } from "react";
import { toast } from "sonner";
import type { ApiClient } from "@/api/client";
import { Skeleton } from "@/components/ui/skeleton";
import { FormAlert } from "@/forms/FormAlert";
import { useI18n } from "@/i18n/context";
import { apiErrorMessage } from "@/query/apiErrorMessage";
import { apiQuery } from "@/query/queries";
import { useSession } from "@/query/session";
import { EditSheet, EditSheetBody } from "@/ui/EditSheet";

/** Панель настройки «Медицинские справки», открытая при [open]. */
export function MedicalCertificatesSheet({
  api,
  open,
  onOpenChange,
}: {
  api: ApiClient;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const { t } = useI18n();
  return (
    <EditSheet open={open} onOpenChange={onOpenChange} title={t("medicalCertificates.title")}>
      <MedicalCertificatesPanel api={api} />
    </EditSheet>
  );
}

/**
 * Переключатель настройки: применяется сразу. Отказ сервера (например, открытые задачи на
 * подтверждение справок) показывается сообщением, переключатель остаётся в сохранённом положении.
 */
function MedicalCertificatesPanel({ api }: { readonly api: ApiClient }) {
  const { t } = useI18n();
  const id = useId();
  const queryClient = useQueryClient();
  const branchId = useSession(api).currentBranch.id;
  const query = apiQuery(api, branchId, "org/medical-certificates");
  const settings = useQuery(query);
  const [failure, setFailure] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  if (settings.data === undefined) {
    return (
      <EditSheetBody>
        {settings.isError && <FormAlert message={t("medicalCertificates.loadError")} />}
        {settings.isPending && <Skeleton className="h-6 w-full" />}
      </EditSheetBody>
    );
  }

  const toggle = async (enabled: boolean) => {
    setSaving(true);
    setFailure(null);
    const result = await api.call("org/medical-certificates/update", { enabled });
    setSaving(false);
    if (!result.ok) {
      setFailure(apiErrorMessage(t, result.error));
      return;
    }
    queryClient.setQueryData(query.queryKey, result.value);
    await queryClient.invalidateQueries({ queryKey: ["api", branchId, "clients/detail"] });
    toast.success(t("medicalCertificates.saved"));
  };

  return (
    <EditSheetBody>
      {failure !== null && <FormAlert message={failure} />}
      <div className="space-y-1">
        <label htmlFor={id} className="flex items-center gap-2 text-sm font-medium">
          <input
            id={id}
            type="checkbox"
            role="switch"
            checked={settings.data.enabled}
            disabled={saving}
            aria-describedby={`${id}-hint`}
            onChange={(event) => {
              void toggle(event.target.checked);
            }}
            className="size-4 accent-primary"
          />
          {t("medicalCertificates.enabled")}
        </label>
        <p id={`${id}-hint`} className="text-xs text-muted-foreground">
          {t("medicalCertificates.enabledHint")}
        </p>
      </div>
    </EditSheetBody>
  );
}
