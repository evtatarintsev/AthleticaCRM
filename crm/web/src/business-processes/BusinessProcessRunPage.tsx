import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useEffect, useRef } from "react";
import type { ApiClient } from "@/api/client";
import type {
  BranchId,
  BusinessProcessRunDetailResponse,
  BusinessProcessRetryRequest,
  BusinessProcessRunId,
  BusinessProcessRunSource,
  BusinessProcessStep,
  BusinessProcessStepAttempt,
  BusinessProcessStepId,
  Instant,
  MembershipId,
} from "@/api/generated/contracts";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import { FormAlert } from "@/forms/FormAlert";
import { useI18n, type PlainMessageKey } from "@/i18n/context";
import { apiErrorMessage } from "@/query/apiErrorMessage";
import { apiErrorOf } from "@/query/apiFailure";
import { apiQuery, sessionQuery } from "@/query/queries";
import { useSession } from "@/query/session";
import { BackLink } from "@/ui/BackLink";
import { PageHeader } from "@/ui/PageHeader";
import { ProcessRunGraph } from "./ProcessRunGraph";
import { blockLabels, eventLabels } from "./processEditorLabels";
import {
  emailResultPending,
  emailStatusLabels,
  runStateLabels,
  stepStateLabels,
} from "./processRunLabels";

const objectLinkClass = "text-primary underline-offset-4 hover:underline";

/** Карточка использует снимок опубликованной версии из ответа запуска. */
export function BusinessProcessRunPage({
  api,
  runId,
  stepId,
}: {
  readonly api: ApiClient;
  readonly runId: BusinessProcessRunId;
  readonly stepId: BusinessProcessStepId | undefined;
}) {
  const { t } = useI18n();
  const queryClient = useQueryClient();
  const branchId = useSession(api).currentBranch.id;
  const detail = useQuery({
    ...apiQuery(api, branchId, "business-processes/runs/detail", { id: runId }),
    gcTime: 0,
    refetchInterval: ({ state }) => {
      const runState = state.data?.run.state;
      return runState === "READY" || runState === "WAITING_EMAIL" ? 5_000 : false;
    },
  });
  const result = detail.isError ? undefined : detail.data;
  const currentStep = result?.steps.find(({ nodeId }) => nodeId === result.currentNodeId);
  const processingEmailResult =
    result?.run.state === "WAITING_EMAIL" && emailResultPending(currentStep);
  const loadError = detail.error === null ? undefined : apiErrorOf(detail.error);
  const permissionDenied = loadError?.kind === "business" && loadError.code === "PERMISSION_DENIED";
  useEffect(() => {
    if (permissionDenied) {
      void queryClient.invalidateQueries({ queryKey: sessionQuery(api).queryKey });
    }
  }, [api, permissionDenied, queryClient]);

  return (
    <section className="space-y-4">
      <BackLink link={{ to: "/business-processes/runs" }} />
      {detail.isPending && <Skeleton className="h-96 w-full" />}
      {detail.isError && (
        <FormAlert
          message={t(
            permissionDenied ? "businessProcesses.noAccess" : "businessProcesses.runLoadError",
          )}
        />
      )}
      {result !== undefined && (
        <>
          <PageHeader
            title={result.run.processName}
            description={`${t("businessProcesses.runDetails")} · ${t(eventLabels[result.run.eventType])} · ${t("businessProcesses.runVersion", { version: result.version.versionNumber })}`}
          />
          <dl className="grid gap-3 rounded-lg border p-4 text-sm sm:grid-cols-2 lg:grid-cols-4">
            <div>
              <dt className="text-muted-foreground">{t("businessProcesses.runStatus")}</dt>
              <dd>
                {t(
                  processingEmailResult
                    ? "businessProcesses.emailResultPending"
                    : runStateLabels[result.run.state],
                )}
              </dd>
            </div>
            <TimeField label="businessProcesses.runCreatedAt" value={result.run.createdAt} />
            <TimeField label="businessProcesses.runStartedAt" value={result.run.startedAt} />
            <TimeField label="businessProcesses.runFinishedAt" value={result.run.finishedAt} />
            {result.nextAttemptAt !== null && (
              <TimeField label="businessProcesses.nextAttemptAt" value={result.nextAttemptAt} />
            )}
            {result.run.source !== null && (
              <div className="sm:col-span-2">
                <dt className="text-muted-foreground">{t("businessProcesses.relatedRecords")}</dt>
                <dd className="flex flex-wrap gap-x-4">
                  <Link
                    to="/clients/$clientId"
                    params={{ clientId: result.run.source.clientId }}
                    className={objectLinkClass}
                  >
                    {result.run.source.clientName}
                  </Link>
                  <MembershipLink source={result.run.source} id={result.run.source.membershipId} />
                </dd>
              </div>
            )}
          </dl>
          <RunRetry key={`${branchId}/${runId}`} api={api} branchId={branchId} detail={result} />
          <ProcessRunGraph key={result.run.id} detail={result} />
          <h2 className="text-lg font-semibold">{t("businessProcesses.runSteps")}</h2>
          {result.steps.length === 0 ? (
            <p className="text-sm text-muted-foreground">{t("businessProcesses.runNoSteps")}</p>
          ) : (
            <ol className="space-y-3">
              {result.steps.map((step) => {
                const node = result.version.definition?.nodes.find(({ id }) => id === step.nodeId);
                return (
                  <RunStep
                    key={step.id}
                    step={step}
                    name={node === undefined ? step.nodeId : t(blockLabels[node.type])}
                    source={result.run.source}
                    selected={step.id === stepId}
                  />
                );
              })}
            </ol>
          )}
        </>
      )}
    </section>
  );
}

/** Повторяет отказ текущего шага и обновляет карточку того же запуска. */
function RunRetry({
  api,
  branchId,
  detail,
}: {
  readonly api: ApiClient;
  readonly branchId: BranchId;
  readonly detail: BusinessProcessRunDetailResponse;
}) {
  const { t } = useI18n();
  const queryClient = useQueryClient();
  const submitting = useRef(false);
  const { run, currentNodeId, steps } = detail;
  const failedStep = steps.find((step) => step.nodeId === currentNodeId && step.state === "FAILED");
  const lastFailureId = run.state === "FAILED" ? failedStep?.lastFailureId : undefined;
  const retry = useMutation({
    mutationFn: (request: BusinessProcessRetryRequest) =>
      api.call("business-processes/runs/retry", request),
    onSuccess: async (result) => {
      if (
        result.ok ||
        (result.error.kind === "business" &&
          (result.error.code === "BUSINESS_PROCESS_FAILURE_CHANGED" ||
            result.error.code === "PERMISSION_DENIED"))
      ) {
        await Promise.all([
          queryClient.invalidateQueries({
            queryKey: apiQuery(api, branchId, "business-processes/runs/detail", { id: run.id })
              .queryKey,
          }),
          queryClient.invalidateQueries({
            queryKey: ["api", branchId, "business-processes/runs/list"],
          }),
        ]);
      }
    },
    onSettled: () => {
      submitting.current = false;
    },
  });
  const error = retry.data?.ok === false ? retry.data.error : undefined;
  const failureChanged =
    error?.kind === "business" && error.code === "BUSINESS_PROCESS_FAILURE_CHANGED";

  if (run.state === "FAILED" && failedStep === undefined) {
    return <FormAlert message={t("businessProcesses.currentStepInvalid")} />;
  }
  if (lastFailureId == null && error === undefined) {
    return null;
  }

  return (
    <div className="space-y-2">
      {error !== undefined && (
        <FormAlert
          message={
            failureChanged ? t("businessProcesses.retryConflict") : apiErrorMessage(t, error)
          }
        />
      )}
      {lastFailureId != null && (
        <Button
          disabled={retry.isPending}
          onClick={() => {
            if (submitting.current) {
              return;
            }
            submitting.current = true;
            retry.mutate({ runId: run.id, lastFailureId });
          }}
        >
          {t("businessProcesses.retryStep")}
        </Button>
      )}
    </div>
  );
}

function TimeField({
  label,
  value,
}: {
  readonly label: PlainMessageKey;
  readonly value: Instant | null;
}) {
  const { t, format } = useI18n();
  return (
    <div>
      <dt className="text-muted-foreground">{t(label)}</dt>
      <dd>{value === null ? "—" : <time dateTime={value}>{format.dateTime(value)}</time>}</dd>
    </div>
  );
}

function MembershipLink({
  source,
  id,
}: {
  readonly source: BusinessProcessRunSource;
  readonly id: MembershipId;
}) {
  const { t } = useI18n();
  return (
    <Link
      to="/clients/$clientId"
      params={{ clientId: source.clientId }}
      search={{ membership: id }}
      className={objectLinkClass}
    >
      {id === source.membershipId ? source.membershipName : t("businessProcesses.openMembership")}
    </Link>
  );
}

function RunStep({
  name,
  step,
  source,
  selected,
}: {
  readonly name: string;
  readonly step: BusinessProcessStep;
  readonly source: BusinessProcessRunSource | null;
  readonly selected: boolean;
}) {
  const { t, format } = useI18n();
  const { email, result } = step;
  const item = useRef<HTMLLIElement>(null);
  useEffect(() => {
    if (selected) {
      item.current?.scrollIntoView({ block: "start" });
      item.current?.focus({ preventScroll: true });
    }
  }, [selected]);

  return (
    <li
      ref={item}
      id={step.id}
      tabIndex={selected ? -1 : undefined}
      aria-current={selected ? "step" : undefined}
      className="scroll-mt-20 space-y-3 rounded-lg border p-4 text-sm aria-[current=step]:border-primary"
    >
      <div className="flex flex-wrap items-baseline justify-between gap-2">
        <h3 className="font-semibold">{name}</h3>
        <p>
          {t(
            emailResultPending(step)
              ? "businessProcesses.emailResultPending"
              : stepStateLabels[step.state],
          )}
        </p>
      </div>
      <dl className="flex flex-wrap gap-x-6 gap-y-2">
        <TimeField label="businessProcesses.runStartedAt" value={step.startedAt} />
        <TimeField label="businessProcesses.runFinishedAt" value={step.finishedAt} />
        {result?.endDate != null && (
          <div>
            <dt className="text-muted-foreground">{t("businessProcesses.runEndDate")}</dt>
            <dd>{format.date(result.endDate)}</dd>
          </div>
        )}
      </dl>
      {typeof result?.matched === "boolean" && (
        <p>
          {t("businessProcesses.chosenBranch", {
            branch: t(
              result.matched ? "businessProcesses.condition.yes" : "businessProcesses.condition.no",
            ),
          })}
        </p>
      )}
      {email !== null && (
        <div>
          <p className="font-medium">{t(emailStatusLabels[email.status])}</p>
          <p className="text-muted-foreground">
            {t(
              email.status === "SENT"
                ? "businessProcesses.emailAcceptedHint"
                : "businessProcesses.emailRetryHint",
            )}
          </p>
        </div>
      )}
      <div className="flex flex-wrap gap-x-4 gap-y-1">
        {source !== null && result?.membershipId != null && (
          <MembershipLink source={source} id={result.membershipId} />
        )}
        {result?.taskId != null && (
          <Link to="/tasks" search={{ task: result.taskId }} className={objectLinkClass}>
            {t("businessProcesses.openTask")}
          </Link>
        )}
        {result?.notificationId != null && (
          <Link
            to="/notifications/$notificationId"
            params={{ notificationId: result.notificationId }}
            className={objectLinkClass}
          >
            {t("businessProcesses.openNotification")}
          </Link>
        )}
      </div>
      {step.attempts.length > 0 && (
        <div>
          <h4 className="mb-1 font-medium">{t("businessProcesses.attempts")}</h4>
          <ol className="divide-y rounded-md border">
            {step.attempts.map((attempt) => (
              <Attempt key={attempt.attemptNumber} attempt={attempt} />
            ))}
          </ol>
        </div>
      )}
    </li>
  );
}

function Attempt({ attempt }: { readonly attempt: BusinessProcessStepAttempt }) {
  const { t, format } = useI18n();
  const { error, startedAt, finishedAt } = attempt;
  const outcome =
    attempt.outcome === "SUCCEEDED"
      ? runStateLabels.SUCCEEDED
      : attempt.outcome === "FAILED"
        ? runStateLabels.FAILED
        : "businessProcesses.attemptInProgress";
  return (
    <li className="space-y-1 p-3">
      <div className="flex flex-wrap justify-between gap-x-4">
        <p className="font-medium">
          {t("businessProcesses.attempt", { number: attempt.attemptNumber })} · {t(outcome)}
        </p>
        <p className="text-muted-foreground">
          <time dateTime={startedAt}>{format.dateTime(startedAt)}</time>
          {finishedAt !== null && (
            <>
              {" "}
              – <time dateTime={finishedAt}>{format.dateTime(finishedAt)}</time>
            </>
          )}
        </p>
      </div>
      {error !== null && (
        <p className="break-words text-destructive">
          {error.message} <span className="text-muted-foreground">({error.code})</span>
        </p>
      )}
    </li>
  );
}
