import { skipToken, useQuery } from "@tanstack/react-query";
import { useEffect, useId, useState, type ReactNode } from "react";
import type { ApiClient } from "@/api/client";
import type {
  BranchId,
  BusinessProcessDraftDefinition,
  BusinessProcessDraftCondition,
  BusinessProcessPreviewComparison,
  BusinessProcessIssue,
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
import { comparisonValueLabel } from "./ProcessBlockSummary";
import {
  blockLabels,
  eventLabels,
  fieldLabels,
  operatorLabels,
  outputLabels,
} from "./processEditorLabels";

interface PreviewProps {
  readonly api: ApiClient;
  readonly branchId: BranchId;
  readonly definition: BusinessProcessDraftDefinition;
  readonly onIssues: (issues: readonly BusinessProcessIssue[]) => void;
  readonly disabled: boolean;
}

export function ProcessPreview({ api, branchId, definition, disabled, onIssues }: PreviewProps) {
  const { t } = useI18n();
  const [snapshot, setSnapshot] = useState<BusinessProcessDraftDefinition | null>(null);
  const [example, setExample] = useState<Example>({ client: null, membershipId: null });
  const [openCount, setOpenCount] = useState(0);
  return (
    <Dialog
      open={snapshot !== null}
      onOpenChange={(open) => {
        if (open) {
          setOpenCount((count) => count + 1);
        }
        setSnapshot(open ? definition : null);
      }}
    >
      <DialogTrigger asChild>
        <Button type="button" variant="outline" disabled={disabled}>
          {t(
            example.membershipId === null
              ? "businessProcesses.preview"
              : "businessProcesses.previewAgain",
          )}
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
        {snapshot !== null && (
          <PreviewForm
            api={api}
            branchId={branchId}
            definition={snapshot}
            example={example}
            setExample={setExample}
            openCount={openCount}
            onIssues={(issues) => {
              setSnapshot(null);
              onIssues(issues);
            }}
          />
        )}
      </DialogContent>
    </Dialog>
  );
}

interface Example {
  readonly client: PickedClient | null;
  readonly membershipId: MembershipId | null;
}

function PreviewForm({
  api,
  branchId,
  definition,
  example,
  setExample,
  onIssues,
  openCount,
}: Pick<PreviewProps, "api" | "branchId" | "definition" | "onIssues"> & {
  readonly example: Example;
  readonly setExample: (example: Example) => void;
  readonly openCount: number;
}) {
  const { t, format } = useI18n();
  const [pickerOpen, setPickerOpen] = useState(false);
  const { client, membershipId } = example;
  const request = client === null ? null : { clientId: client.id };
  const memberships = useQuery({
    queryKey: ["api", branchId, "memberships/list", request],
    queryFn:
      request === null
        ? skipToken
        : async () => unwrap(await api.call("memberships/list", request)),
  });
  const [run, setRun] = useState<{ membershipId: MembershipId; attempt: number } | null>(() =>
    membershipId === null ? null : { membershipId, attempt: 0 },
  );
  const id = useId();
  const preview = useQuery({
    queryKey: ["process-preview", id, branchId, openCount, run, definition],
    queryFn:
      run === null
        ? skipToken
        : () =>
            api.call("business-processes/preview", { definition, membershipId: run.membershipId }),
    gcTime: 0,
    staleTime: Infinity,
  });
  const error = preview.data?.ok === false ? preview.data.error : null;
  const issues = error?.kind === "business" ? error.processIssues : undefined;
  useEffect(() => {
    if (issues !== undefined) {
      onIssues(issues);
    }
  }, [issues, onIssues]);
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
        if (!preview.isFetching && membershipId !== null) {
          setRun({ membershipId, attempt: (run?.attempt ?? 0) + 1 });
        }
      }}
    >
      <fieldset disabled={preview.isFetching} className="min-w-0 space-y-3">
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
              setExample({ client, membershipId: id });
              setRun(null);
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
              setExample({ client: picked, membershipId: null });
              setRun(null);
            }
            return Promise.resolve(null);
          }}
        />
      )}
      {preview.isFetching && <p role="status">{t("businessProcesses.previewRunning")}</p>}
      {error !== null && issues === undefined && <FormAlert message={apiErrorMessage(t, error)} />}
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

function PreviewCondition({
  condition,
  comparisons,
  path,
}: {
  readonly condition: BusinessProcessDraftCondition;
  readonly comparisons: ReadonlyMap<string, BusinessProcessPreviewComparison>;
  readonly path: string;
}) {
  const { t } = useI18n();
  if (condition.type === "compare") {
    const { field, operator, value } = condition.comparison;
    const result = comparisons.get(`${path}.comparison`);
    if (result === undefined || field === null || operator === null || value === null) {
      return null;
    }
    return (
      <p>
        {t("businessProcesses.previewComparison", {
          field: t(fieldLabels[field]),
          actual:
            result.actual === null
              ? t("clients.detail.subscriptionUnlimited")
              : comparisonValueLabel(result.actual, t),
          operator: t(operatorLabels[operator]),
          expected: comparisonValueLabel(value, t),
          result: t(outputLabels[result.matched ? "onTrue" : "onFalse"]),
        })}
      </p>
    );
  }
  return (
    <div>
      {condition.conditions.length > 1 && (
        <p>
          {t(
            condition.type === "all"
              ? "businessProcesses.condition.all"
              : "businessProcesses.condition.any",
          )}
        </p>
      )}
      <ul className={condition.conditions.length > 1 ? "list-disc pl-5" : undefined}>
        {condition.conditions.map((child, index) => {
          const childPath = `${path}.conditions[${String(index)}]`;
          return (
            <li key={childPath}>
              <PreviewCondition condition={child} comparisons={comparisons} path={childPath} />
            </li>
          );
        })}
      </ul>
    </div>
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

  const actions = steps.flatMap(({ outcome }) => {
    switch (outcome.type) {
      case "membership_close":
        return [t(blockLabels.membership_close)];
      case "membership_extend":
        return [t(blockLabels.membership_extend)];
      case "task_create":
        return [outcome.title];
      case "notification_send":
        return [outcome.title];
      case "email_send":
        return [outcome.subject];
      case "start":
      case "end":
      case "condition":
        return [];
    }
  });

  return (
    <section className="space-y-2 border-t pt-3">
      <h3 className="font-medium">{t("businessProcesses.previewSummary")}</h3>
      {actions.length === 0 ? (
        <p>{t("businessProcesses.previewNoActions")}</p>
      ) : (
        <ol className="list-decimal pl-5">
          {actions.map((action, index) => (
            <li key={index}>{action}</li>
          ))}
        </ol>
      )}
      <h3 className="font-medium">{t("businessProcesses.previewPath")}</h3>
      {employees.isError && <FormAlert message={t("businessProcesses.employeeLoadError")} />}
      <ol role="list" className="space-y-2">
        {steps.map(({ nodeId, outcome }) => {
          const node = definition.nodes.find(({ id }) => id === nodeId);
          const name = t(
            outcome.type === "start"
              ? eventLabels[definition.eventType]
              : blockLabels[outcome.type],
          );
          return (
            <li key={nodeId} className="rounded border p-3 text-sm [overflow-wrap:anywhere]">
              <h4 className="font-medium">{name}</h4>
              <PreviewOutcome
                outcome={outcome}
                condition={node?.type === "condition" ? node.condition : null}
                client={client}
                employeeName={employeeName}
              />
            </li>
          );
        })}
      </ol>
    </section>
  );
}

function PreviewOutcome({
  outcome,
  condition,
  client,
  employeeName,
}: {
  readonly outcome: BusinessProcessPreviewOutcome;
  readonly condition: BusinessProcessDraftCondition | null;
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
        <div className="space-y-1">
          <p>
            {t("businessProcesses.chosenBranch", {
              branch: t(outputLabels[outcome.matched ? "onTrue" : "onFalse"]),
            })}
          </p>
          {condition !== null && (
            <PreviewCondition
              condition={condition}
              path="condition"
              comparisons={new Map(outcome.comparisons.map((result) => [result.path, result]))}
            />
          )}
        </div>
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
