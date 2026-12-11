import { skipToken, useMutation, useQuery } from "@tanstack/react-query";
import { useState, type ReactNode } from "react";
import type { ApiClient } from "@/api/client";
import type {
  BranchId,
  BusinessProcessDraftDefinition,
  BusinessProcessPreviewOutcome,
  BusinessProcessPreviewStep,
  EmployeeId,
  MembershipId,
} from "@/api/generated/contracts";
import { ClientPickerSheet, type PickedClient } from "@/clients/ClientPickerSheet";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import { FormAlert } from "@/forms/FormAlert";
import { useI18n, type PlainMessageKey } from "@/i18n/context";
import { apiErrorMessage } from "@/query/apiErrorMessage";
import { unwrap } from "@/query/apiFailure";
import { apiQuery } from "@/query/queries";
import { DraftSelect } from "./ProcessFormFields";
import { fromProcessCanvas, type ProcessCanvas } from "./processCanvas";
import { blockLabels, outputLabels } from "./processEditorLabels";

interface PreviewProps {
  readonly api: ApiClient;
  readonly branchId: BranchId;
  readonly canvas: ProcessCanvas;
  readonly disabled: boolean;
}

export function ProcessPreview({ api, branchId, canvas, disabled }: PreviewProps) {
  const { t } = useI18n();
  const [definition, setDefinition] = useState<BusinessProcessDraftDefinition | null>(null);
  return (
    <Dialog
      open={definition !== null}
      onOpenChange={(open) => {
        setDefinition(open ? fromProcessCanvas(canvas).definition : null);
      }}
    >
      <DialogTrigger asChild>
        <Button type="button" variant="outline" disabled={disabled}>
          {t("businessProcesses.preview")}
        </Button>
      </DialogTrigger>
      <DialogContent
        closeLabel={t("action.close")}
        className="max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-2xl"
      >
        <DialogHeader>
          <DialogTitle>{t("businessProcesses.preview")}</DialogTitle>
          <DialogDescription>{t("businessProcesses.previewHint")}</DialogDescription>
        </DialogHeader>
        {definition !== null && (
          <PreviewForm api={api} branchId={branchId} definition={definition} />
        )}
      </DialogContent>
    </Dialog>
  );
}

function PreviewForm({
  api,
  branchId,
  definition,
}: Pick<PreviewProps, "api" | "branchId"> & {
  readonly definition: BusinessProcessDraftDefinition;
}) {
  const { t, format } = useI18n();
  const [pickerOpen, setPickerOpen] = useState(false);
  const [client, setClient] = useState<PickedClient | null>(null);
  const [membershipId, setMembershipId] = useState<MembershipId | null>(null);
  const request = client === null ? null : { clientId: client.id };
  const memberships = useQuery({
    queryKey: ["api", branchId, "memberships/list", request],
    queryFn:
      request === null
        ? skipToken
        : async () => unwrap(await api.call("memberships/list", request)),
  });
  const preview = useMutation({
    mutationFn: (selected: MembershipId) =>
      api.call("business-processes/preview", { definition, membershipId: selected }),
  });
  const labelCounts = new Map<string, number>();
  const options = (memberships.data?.memberships ?? [])
    .map(({ id, name, issuedOn, state, sessionsTotal, sessionsRemaining }) => {
      const remaining =
        sessionsTotal === null
          ? t("clients.detail.subscriptionUnlimited")
          : t("clients.detail.subscriptionSessions", {
              remaining: sessionsRemaining ?? 0,
              total: sessionsTotal,
            });
      const label = [
        name,
        format.date(issuedOn),
        state.type === "active" ? format.date(state.endDate) : null,
        remaining,
      ]
        .filter((part) => part !== null)
        .join(" · ");
      labelCounts.set(label, (labelCounts.get(label) ?? 0) + 1);
      return { value: id, label };
    })
    .map(({ value, label }) => ({
      value,
      label: labelCounts.get(label) === 1 ? label : `${label} · ${value}`,
    }));

  return (
    <form
      className="min-w-0 space-y-4"
      onSubmit={(event) => {
        event.preventDefault();
        if (!preview.isPending && membershipId !== null) {
          preview.mutate(membershipId);
        }
      }}
    >
      <fieldset disabled={preview.isPending} className="min-w-0 space-y-3">
        <div className="flex flex-wrap items-center gap-2">
          <Button
            type="button"
            variant="outline"
            onClick={() => {
              setPickerOpen(true);
            }}
          >
            {t("businessProcesses.previewClient")}
          </Button>
          {client?.name}
        </div>
        {client !== null && memberships.isError && (
          <FormAlert message={t("businessProcesses.previewMembershipLoadError")} />
        )}
        {client !== null && memberships.isPending && (
          <p role="status">{t("businessProcesses.previewMembershipLoading")}</p>
        )}
        {memberships.data !== undefined && options.length === 0 && (
          <p>{t("businessProcesses.previewNoMemberships")}</p>
        )}
        {options.length > 0 && (
          <DraftSelect
            label={t("businessProcesses.previewSubscription")}
            value={membershipId}
            options={options}
            onChange={(id) => {
              setMembershipId(id);
              preview.reset();
            }}
          />
        )}
        <Button type="submit" disabled={membershipId === null}>
          {t("businessProcesses.previewRun")}
        </Button>
      </fieldset>
      {pickerOpen && (
        <ClientPickerSheet
          api={api}
          branchId={branchId}
          title={t("businessProcesses.previewClient")}
          open
          onOpenChange={setPickerOpen}
          mode="single"
          allowArchived
          unavailable={new Map()}
          onSubmit={([picked]) => {
            if (picked !== undefined) {
              setClient(picked);
              setMembershipId(null);
              preview.reset();
            }
            return Promise.resolve(null);
          }}
        />
      )}
      {preview.isPending && <p role="status">{t("businessProcesses.previewRunning")}</p>}
      {preview.data?.ok === false && <FormAlert message={apiErrorMessage(t, preview.data.error)} />}
      {preview.data?.ok === true && client !== null && (
        <PreviewPath
          api={api}
          branchId={branchId}
          client={client}
          definition={definition}
          steps={preview.data.value.steps}
        />
      )}
    </form>
  );
}

function PreviewPath({
  api,
  branchId,
  client,
  definition,
  steps,
}: Pick<PreviewProps, "api" | "branchId"> & {
  readonly client: PickedClient;
  readonly definition: BusinessProcessDraftDefinition;
  readonly steps: readonly BusinessProcessPreviewStep[];
}) {
  const { t } = useI18n();
  const employees = useQuery({
    ...apiQuery(api, branchId, "employees/list"),
    enabled: steps.some(
      ({ outcome }) =>
        outcome.type === "notification_send" ||
        (outcome.type === "task_create" && outcome.assigneeId !== null),
    ),
  });
  const employeeName = (id: EmployeeId) =>
    employees.data?.employees.find((employee) => employee.id === id)?.name ?? id;

  return (
    <section className="space-y-2 border-t pt-3">
      <h3 className="font-medium">{t("businessProcesses.previewPath")}</h3>
      {employees.isError && <FormAlert message={t("businessProcesses.employeeLoadError")} />}
      <ol role="list" className="space-y-2">
        {steps.map(({ nodeId, outcome }) => {
          const index = definition.nodes.findIndex(({ id }) => id === nodeId);
          const name = t(blockLabels[outcome.type]);
          return (
            <li key={nodeId} className="rounded border p-3 text-sm [overflow-wrap:anywhere]">
              <h4 className="font-medium">
                {index < 0 ? name : t("businessProcesses.blockOption", { number: index + 1, name })}
              </h4>
              <PreviewOutcome outcome={outcome} client={client} employeeName={employeeName} />
            </li>
          );
        })}
      </ol>
    </section>
  );
}

function PreviewOutcome({
  outcome,
  client,
  employeeName,
}: {
  readonly outcome: BusinessProcessPreviewOutcome;
  readonly client: PickedClient;
  readonly employeeName: (id: EmployeeId) => string;
}) {
  const { t, format } = useI18n();
  let fields: [PlainMessageKey, ReactNode][];
  switch (outcome.type) {
    case "start":
    case "end":
      return null;
    case "condition":
      return (
        <p>
          {t("businessProcesses.chosenBranch", {
            branch: t(outputLabels[outcome.matched ? "onTrue" : "onFalse"]),
          })}
        </p>
      );
    case "membership_close":
      fields = [
        [
          "businessProcesses.previewClosedOn",
          <time dateTime={outcome.closedOn}>{format.date(outcome.closedOn)}</time>,
        ],
      ];
      break;
    case "membership_extend":
      fields = [
        [
          "businessProcesses.previewEndDate",
          <time dateTime={outcome.endDate}>{format.date(outcome.endDate)}</time>,
        ],
        ["businessProcesses.extendReason", outcome.reason],
      ];
      break;
    case "task_create":
      fields = [
        [
          "businessProcesses.previewTaskClient",
          outcome.clientId === client.id ? client.name : outcome.clientId,
        ],
        ["businessProcesses.taskTitle", outcome.title],
        ["businessProcesses.taskDescription", outcome.description],
        [
          "businessProcesses.taskAssignee",
          outcome.assigneeId === null
            ? t("businessProcesses.taskUnassigned")
            : employeeName(outcome.assigneeId),
        ],
        [
          "businessProcesses.taskDueDate",
          outcome.dueDate === null ? (
            t("businessProcesses.previewNoDueDate")
          ) : (
            <time dateTime={outcome.dueDate}>{format.dateTime(outcome.dueDate)}</time>
          ),
        ],
      ];
      break;
    case "notification_send":
      fields = [
        ["businessProcesses.recipient", employeeName(outcome.employeeId)],
        ["businessProcesses.notificationTitle", outcome.title],
        ["businessProcesses.messageText", outcome.text],
      ];
      break;
    case "email_send":
      fields = [
        ["businessProcesses.recipient", outcome.to.join(", ")],
        ["businessProcesses.emailSubject", outcome.subject],
        ["businessProcesses.messageText", outcome.text],
      ];
      break;
  }
  return (
    <dl className="mt-1 grid gap-x-4 gap-y-1 sm:grid-cols-[minmax(0,12rem)_1fr]">
      {fields.map(([label, value]) => (
        <div key={label} className="contents">
          <dt className="text-muted-foreground">{t(label)}</dt>
          <dd className="whitespace-pre-wrap">{value}</dd>
        </div>
      ))}
    </dl>
  );
}
