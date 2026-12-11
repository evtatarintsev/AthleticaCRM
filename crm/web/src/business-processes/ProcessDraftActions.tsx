import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { useId, useState } from "react";
import type { ApiClient } from "@/api/client";
import type { BranchId, BusinessProcessCreateRequest } from "@/api/generated/contracts";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Skeleton } from "@/components/ui/skeleton";
import { FormAlert } from "@/forms/FormAlert";
import { useI18n } from "@/i18n/context";
import { apiErrorMessage } from "@/query/apiErrorMessage";
import { apiQuery } from "@/query/queries";
import { DraftSelect } from "./ProcessFormFields";
import { eventLabels } from "./processEditorLabels";

type NewDraft = { readonly templateKey: string } | BusinessProcessCreateRequest;

/** Создание черновика и установка шаблона из списка процессов. */
export function ProcessDraftActions({
  api,
  branchId,
}: {
  readonly api: ApiClient;
  readonly branchId: BranchId;
}) {
  const { t } = useI18n();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const [panel, setPanel] = useState<"create" | "catalog" | null>(null);
  const [name, setName] = useState("");
  const [eventType, setEventType] = useState<BusinessProcessCreateRequest["eventType"] | null>(
    null,
  );
  const nameId = useId();
  const events = useQuery({
    ...apiQuery(api, branchId, "business-processes/editor-capabilities", {}),
    enabled: panel === "create",
  });
  const catalog = useQuery({
    ...apiQuery(api, branchId, "business-processes/catalog"),
    enabled: panel === "catalog",
  });
  const create = useMutation({
    mutationFn: async (request: NewDraft) => {
      const result =
        "templateKey" in request
          ? await api.call("business-processes/install-template", request)
          : await api.call("business-processes/create", request);
      if (result.ok) {
        void queryClient.invalidateQueries({
          queryKey: ["api", branchId, "business-processes/list"],
        });
        await navigate({
          to: "/business-processes/$processId",
          params: { processId: result.value.id },
        });
      }
      return result;
    },
  });
  const options = (events.data?.events ?? []).map((value) => ({
    value,
    label: t(eventLabels[value]),
  }));

  return (
    <div className="mb-4 space-y-3">
      <div className="flex flex-wrap gap-2">
        <Button
          aria-expanded={panel === "create"}
          disabled={create.isPending}
          onClick={() => {
            create.reset();
            setPanel(panel === "create" ? null : "create");
          }}
        >
          {t("businessProcesses.createDraft")}
        </Button>
        <Button
          variant="outline"
          aria-expanded={panel === "catalog"}
          disabled={create.isPending}
          onClick={() => {
            create.reset();
            setPanel(panel === "catalog" ? null : "catalog");
          }}
        >
          {t("businessProcesses.catalog")}
        </Button>
      </div>
      {create.data?.ok === false && <FormAlert message={apiErrorMessage(t, create.data.error)} />}
      {panel === "create" && (
        <form
          className="rounded-lg border p-4"
          onSubmit={(event) => {
            event.preventDefault();
            if (!create.isPending && name.trim() !== "" && eventType !== null) {
              create.mutate({ name: name.trim(), eventType });
            }
          }}
        >
          <fieldset disabled={create.isPending} className="max-w-sm space-y-3">
            <div className="space-y-1">
              <label htmlFor={nameId} className="block text-sm font-medium">
                {t("businessProcesses.name")}
              </label>
              <Input
                id={nameId}
                required
                value={name}
                onChange={(event) => {
                  setName(event.target.value);
                }}
              />
            </div>
            {events.isError && <FormAlert message={t("businessProcesses.loadError")} />}
            {events.isPending && <Skeleton className="h-10 w-full" />}
            {events.data !== undefined && (
              <DraftSelect
                label={t("businessProcesses.event")}
                options={options}
                value={eventType}
                onChange={setEventType}
              />
            )}
            <Button
              type="submit"
              disabled={name.trim() === "" || !options.some(({ value }) => value === eventType)}
            >
              {t("businessProcesses.createDraft")}
            </Button>
          </fieldset>
        </form>
      )}
      {panel === "catalog" && (
        <section className="space-y-3 rounded-lg border p-4">
          <h2 className="font-medium">{t("businessProcesses.catalog")}</h2>
          <p className="text-sm text-muted-foreground">
            {t("businessProcesses.installTemplateHint")}
          </p>
          {catalog.isError && <FormAlert message={t("businessProcesses.loadError")} />}
          {catalog.isPending && <Skeleton className="h-16 w-full" />}
          {catalog.data?.templates.map((template) => (
            <article key={template.key} className="space-y-2 border-t pt-3">
              <h3 className="font-medium">{template.name}</h3>
              <p className="text-sm text-muted-foreground">
                {t(eventLabels[template.eventType])} · {template.description}
              </p>
              <Button
                variant="outline"
                disabled={create.isPending}
                aria-label={t("businessProcesses.installNamedTemplate", { name: template.name })}
                onClick={() => {
                  create.mutate({ templateKey: template.key });
                }}
              >
                {t("businessProcesses.installTemplate")}
              </Button>
            </article>
          ))}
        </section>
      )}
    </div>
  );
}
