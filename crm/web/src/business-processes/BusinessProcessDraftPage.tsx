import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, useBlocker } from "@tanstack/react-router";
import { useEffect, useId, useMemo, useState } from "react";
import { toast } from "sonner";
import type { ApiClient, ApiError } from "@/api/client";
import {
  BusinessProcessIdSchema,
  type BranchId,
  type BusinessProcessDetailResponse,
  type BusinessProcessDraftDefinition,
  type BusinessProcessIssue,
  type BusinessProcessId,
} from "@/api/generated/contracts";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Skeleton } from "@/components/ui/skeleton";
import { FormAlert } from "@/forms/FormAlert";
import { useI18n } from "@/i18n/context";
import { apiErrorMessage } from "@/query/apiErrorMessage";
import { apiQuery } from "@/query/queries";
import { useSession } from "@/query/session";
import { ConfirmDialog } from "@/ui/ConfirmDialog";
import { PageHeader } from "@/ui/PageHeader";
import { ProcessEditor } from "./ProcessEditor";
import { ProcessIssues, type IssueJump } from "./ProcessIssues";
import { ProcessPreview } from "./ProcessPreview";
import { fromProcessCanvas, toProcessCanvas } from "./processCanvas";
import { saveProcessCanvas } from "./processEditorGraph";
import { eventLabels } from "./processEditorLabels";

type Confirmation =
  | {
      command: "publish";
      bindingRevision: number;
      draftRevision: number;
      name: string;
      replaced: ReturnType<typeof activeSummary>;
    }
  | { command: "overwrite" | "disable" | "reload" };

type Command = Confirmation | { command: "save" | "prepareOverwrite" | "refreshBinding" };

/** Карточка процесса открывает черновик по отдельному адресу раздела. */
export function BusinessProcessDraftPage({
  api,
  processId,
}: {
  readonly api: ApiClient;
  readonly processId: string;
}) {
  const { t } = useI18n();
  const branchId = useSession(api).currentBranch.id;
  const parsed = BusinessProcessIdSchema.safeParse(processId);

  return (
    <section>
      <Link
        to="/business-processes"
        className="mb-3 inline-block text-sm text-primary hover:underline"
      >
        {t("businessProcesses.title")}
      </Link>
      {parsed.success ? (
        <DraftLoader
          key={`${branchId}:${parsed.data}`}
          api={api}
          branchId={branchId}
          id={parsed.data}
        />
      ) : (
        <FormAlert message={t("businessProcesses.loadError")} />
      )}
    </section>
  );
}

function DraftLoader({
  api,
  branchId,
  id,
}: {
  readonly api: ApiClient;
  readonly branchId: BranchId;
  readonly id: BusinessProcessId;
}) {
  const { t } = useI18n();
  const detail = useQuery({
    ...apiQuery(api, branchId, "business-processes/detail", { id }),
    staleTime: Infinity,
    gcTime: 0,
  });
  if (detail.isPending) {
    return <Skeleton className="h-96 w-full" />;
  }
  if (detail.data === undefined) {
    return <FormAlert message={t("businessProcesses.loadError")} />;
  }
  return <DraftEditor api={api} branchId={branchId} initial={detail.data} />;
}

function DraftEditor({
  api,
  branchId,
  initial,
}: {
  readonly api: ApiClient;
  readonly branchId: BranchId;
  readonly initial: BusinessProcessDetailResponse;
}) {
  const { t } = useI18n();
  const queryClient = useQueryClient();
  const { id } = initial.draft;
  const [saved, setSaved] = useState(() => ({
    canvas: toProcessCanvas(initial.draft.definition, initial.draft.layout),
    name: initial.draft.name,
    draftRevision: initial.draft.draftRevision,
  }));
  const [canvas, setCanvas] = useState(saved.canvas);
  const [name, setName] = useState(saved.name);
  const dirty = canvas !== saved.canvas || name !== saved.name;
  const leave = useBlocker({
    shouldBlockFn: () => dirty,
    enableBeforeUnload: dirty,
    withResolver: true,
  });
  const [draftConflict, setDraftConflict] = useState(false);
  const [overwriteRevision, setOverwriteRevision] = useState<number | null>(null);
  const [hasUnpublishedChanges, setHasUnpublishedChanges] = useState(initial.hasUnpublishedChanges);
  const [hasPublished, setHasPublished] = useState(initial.latestVersion !== null);
  const [binding, setBinding] = useState({
    revision: initial.bindingRevision,
    active: activeSummary(initial.activeVersion),
  });
  const [bindingBlocked, setBindingBlocked] = useState(false);
  const [error, setError] = useState<ApiError | null>(null);
  const [confirm, setConfirm] = useState<Confirmation | null>(null);
  const [editorKey, setEditorKey] = useState(0);
  const nameId = useId();
  const ownActive = binding.active?.processId === id ? binding.active : null;
  const replaced = ownActive === null ? binding.active : null;
  const bindingConflict =
    error?.kind === "business" && error.code === "BUSINESS_PROCESS_BINDING_REVISION_CONFLICT";
  const definition = useMemo(() => fromProcessCanvas(canvas).definition, [canvas]);
  const definitionKey = JSON.stringify(definition);
  const [checked, setChecked] = useState<{
    definition: BusinessProcessDraftDefinition;
    key: string;
    attempt: number;
  } | null>(null);
  const [jump, setJump] = useState<IssueJump | null>(null);
  const validation = useQuery({
    queryKey: ["process-validation", branchId, id, editorKey, checked?.key, checked?.attempt],
    enabled: checked !== null,
    queryFn: async () =>
      checked === null
        ? null
        : api.call("business-processes/validate", {
            definition: checked.definition,
          }),
    gcTime: 0,
    staleTime: Infinity,
    placeholderData: keepPreviousData,
  });
  const [commandIssues, setCommandIssues] = useState<{
    issues: readonly BusinessProcessIssue[];
    key: string;
    attempt: number;
  } | null>(null);
  const issues =
    commandIssues?.attempt === checked?.attempt &&
    commandIssues !== null &&
    commandIssues.key === checked?.key
      ? commandIssues.issues
      : validation.data?.ok === true
        ? validation.data.value.issues
        : null;
  const stale =
    checked !== null &&
    (checked.key !== definitionKey ||
      (validation.isFetching &&
        (commandIssues?.key !== definitionKey || commandIssues.attempt !== checked.attempt)));
  const validationError =
    !stale && issues === null && validation.data?.ok === false ? validation.data.error : null;

  useEffect(() => {
    if (checked === null || checked.key === definitionKey) {
      return;
    }
    const timer = setTimeout(() => {
      setChecked({ definition, key: definitionKey, attempt: checked.attempt + 1 });
    }, 350);
    return () => {
      clearTimeout(timer);
    };
  }, [checked, definition, definitionKey]);

  function checkProcess() {
    setCommandIssues(null);
    setJump(null);
    setChecked({ definition, key: definitionKey, attempt: (checked?.attempt ?? 0) + 1 });
  }

  function showIssues(issues: readonly BusinessProcessIssue[]) {
    const attempt = (checked?.attempt ?? 0) + 1;
    setCommandIssues({ key: definitionKey, issues, attempt });
    setChecked({ definition, key: definitionKey, attempt });
    setError(null);
  }

  async function refresh(command: "reload" | "refreshBinding") {
    const result = await api.call("business-processes/detail", { id });
    if (!result.ok) {
      setError(result.error);
      return;
    }
    const detail = result.value;
    setBinding({ revision: detail.bindingRevision, active: activeSummary(detail.activeVersion) });
    setBindingBlocked(false);
    if (command === "reload") {
      const { name, draftRevision, definition, layout } = detail.draft;
      const canvas = toProcessCanvas(definition, layout);
      setSaved({ canvas, name, draftRevision });
      setCanvas(canvas);
      setChecked(null);
      setCommandIssues(null);
      setJump(null);
      setName(name);
      setDraftConflict(false);
      setHasUnpublishedChanges(detail.hasUnpublishedChanges);
      setHasPublished(detail.latestVersion !== null);
      setEditorKey((key) => key + 1);
    }
  }

  async function handleFailure(failure: ApiError) {
    if (failure.kind === "business" && failure.processIssues !== undefined) {
      showIssues(failure.processIssues);
      return;
    }
    if (
      failure.kind === "business" &&
      failure.code === "BUSINESS_PROCESS_DRAFT_REVISION_CONFLICT"
    ) {
      setDraftConflict(true);
      return;
    }
    if (
      failure.kind === "business" &&
      failure.code === "BUSINESS_PROCESS_BINDING_REVISION_CONFLICT"
    ) {
      setBindingBlocked(true);
      await refresh("refreshBinding");
    }
    setError(failure);
  }

  const mutation = useMutation({
    mutationFn: async (request: Command) => {
      const { command } = request;
      setError(null);
      switch (command) {
        case "prepareOverwrite": {
          const latest = await api.call("business-processes/detail", { id });
          if (!latest.ok) {
            setError(latest.error);
            return;
          }
          setOverwriteRevision(latest.value.draft.draftRevision);
          setConfirm({ command: "overwrite" });
          return;
        }
        case "save":
        case "overwrite": {
          const draftRevision = command === "overwrite" ? overwriteRevision : saved.draftRevision;
          if (draftRevision === null) {
            return;
          }
          const result = await saveProcessCanvas(
            api,
            { id, name: name.trim(), draftRevision },
            canvas,
          );
          if (!result.ok) {
            await handleFailure(result.error);
            return;
          }
          setDraftConflict(false);
          setName(result.value.name);
          setSaved({ canvas, name: result.value.name, draftRevision: result.value.draftRevision });
          setHasUnpublishedChanges(true);
          toast.success(t("businessProcesses.draftSaved"));
          break;
        }
        case "publish": {
          const result = await api.call("business-processes/publish", {
            id,
            expectedDraftRevision: request.draftRevision,
            expectedBindingRevision: request.bindingRevision,
          });
          if (!result.ok) {
            await handleFailure(result.error);
            return;
          }
          setSaved({ ...saved, draftRevision: result.value.draftRevision });
          setBinding({
            revision: result.value.bindingRevision,
            active: {
              processId: id,
              processName: request.name,
              versionNumber: result.value.versionNumber,
            },
          });
          setHasPublished(true);
          setHasUnpublishedChanges(false);
          toast.success(
            request.replaced === null
              ? t("businessProcesses.published")
              : t("businessProcesses.publishedReplacement", {
                  draft: request.name,
                  active: request.replaced.processName,
                }),
          );
          break;
        }
        case "disable": {
          const result = await api.call("business-processes/disable", {
            id,
            expectedBindingRevision: binding.revision,
          });
          if (!result.ok) {
            await handleFailure(result.error);
            return;
          }
          setBinding({ revision: result.value.bindingRevision, active: null });
          break;
        }
        case "reload":
        case "refreshBinding":
          await refresh(command);
          return;
      }
      void queryClient.invalidateQueries({
        queryKey: ["api", branchId, "business-processes/list"],
      });
    },
  });
  const busy = mutation.isPending || confirm !== null;
  const event = t(eventLabels[canvas.eventType]);
  const confirmedReplacement = confirm?.command === "publish" ? confirm.replaced : null;
  const [beforeLink, afterLink] = t("businessProcesses.publishReplaceDisable", {
    name: "{activeProcess}",
  }).split("{activeProcess}");
  const status =
    ownActive !== null
      ? t("businessProcesses.activeVersion", { version: ownActive.versionNumber })
      : t(hasPublished ? "businessProcesses.disabled" : "businessProcesses.unpublished");

  return (
    <>
      <PageHeader title={name === "" ? t("businessProcesses.draft") : name} description={event} />
      <div className="space-y-3">
        <p className="text-sm text-muted-foreground">
          {t("businessProcesses.draft")} · {status}
          {hasUnpublishedChanges && ` · ${t("businessProcesses.unpublishedChanges")}`}
        </p>
        <div className="max-w-sm space-y-1">
          <label htmlFor={nameId} className="block text-sm font-medium">
            {t("businessProcesses.name")}
          </label>
          <Input
            id={nameId}
            value={name}
            disabled={busy}
            onChange={(event) => {
              setName(event.target.value);
            }}
          />
        </div>
        <div className="flex flex-wrap gap-2">
          <Button
            variant="outline"
            disabled={busy || draftConflict || !dirty || name.trim() === ""}
            onClick={() => {
              mutation.mutate({ command: "save" });
            }}
          >
            {t("businessProcesses.saveDraft")}
          </Button>
          <Button
            disabled={busy || dirty || draftConflict || bindingBlocked}
            onClick={() => {
              setConfirm({
                command: "publish",
                bindingRevision: binding.revision,
                draftRevision: saved.draftRevision,
                name: saved.name,
                replaced,
              });
            }}
          >
            {t("businessProcesses.publish")}
          </Button>
          <Button type="button" variant="outline" disabled={busy} onClick={checkProcess}>
            {t("businessProcesses.check")}
          </Button>
          <ProcessPreview
            key={editorKey}
            api={api}
            branchId={branchId}
            definition={definition}
            disabled={busy || stale || issues?.length !== 0}
            onIssues={showIssues}
          />
          {ownActive !== null && (
            <Button
              variant="outline"
              disabled={busy || bindingBlocked}
              onClick={() => {
                setConfirm({ command: "disable" });
              }}
            >
              {t("businessProcesses.disable")}
            </Button>
          )}
        </div>
        {dirty && (
          <p className="text-sm text-muted-foreground">
            {t("businessProcesses.saveBeforePublish")}
          </p>
        )}
        {replaced !== null && (
          <p className="text-sm text-muted-foreground">
            {t("businessProcesses.publishReplaceWarning", { name: replaced.processName, event })}
          </p>
        )}
        {draftConflict && (
          <div className="space-y-2">
            <FormAlert message={t("businessProcesses.draftConflict")} />
            <Button
              variant="outline"
              className="mr-2"
              disabled={busy || !dirty || name.trim() === ""}
              onClick={() => {
                mutation.mutate({ command: "prepareOverwrite" });
              }}
            >
              {t("businessProcesses.overwriteDraft")}
            </Button>
            <Button
              variant="outline"
              disabled={busy}
              onClick={() => {
                setConfirm({ command: "reload" });
              }}
            >
              {t("businessProcesses.reloadDraft")}
            </Button>
          </div>
        )}
        {bindingConflict && <FormAlert message={t("businessProcesses.publishConflict")} />}
        {bindingBlocked && (
          <Button
            variant="outline"
            disabled={busy}
            onClick={() => {
              mutation.mutate({ command: "refreshBinding" });
            }}
          >
            {t("businessProcesses.refreshBinding")}
          </Button>
        )}
        {error !== null && !bindingConflict && <FormAlert message={apiErrorMessage(t, error)} />}
        {validationError !== null && <FormAlert message={apiErrorMessage(t, validationError)} />}
        {(issues !== null || stale) && (
          <ProcessIssues
            definition={definition}
            issues={issues ?? []}
            stale={stale}
            onChoose={setJump}
          />
        )}
        <ProcessEditor
          key={editorKey}
          api={api}
          branchId={branchId}
          canvas={canvas}
          onChange={(next) => {
            if (JSON.stringify(fromProcessCanvas(next).definition) !== definitionKey) {
              setJump(null);
            }
            setCanvas(next);
          }}
          disabled={busy}
          issues={stale ? [] : (issues ?? [])}
          jump={jump}
        />
      </div>
      {leave.status === "blocked" && (
        <ConfirmDialog
          open
          title={t("businessProcesses.leaveDraft")}
          description={t("businessProcesses.leaveDraftConfirm")}
          confirmLabel={t("businessProcesses.leaveDraft")}
          onOpenChange={(open) => {
            if (!open) {
              leave.reset();
            }
          }}
          onConfirm={() => {
            leave.proceed();
            return Promise.resolve();
          }}
        />
      )}
      {confirm !== null && (
        <ConfirmDialog
          open
          title={t(commandLabels[confirm.command])}
          description={
            confirm.command === "publish" ? (
              confirmedReplacement === null ? (
                t("businessProcesses.publishConfirm")
              ) : (
                <>
                  {t("businessProcesses.publishReplaceDraft", { name: confirm.name, event })}{" "}
                  {beforeLink}
                  <Link
                    to="/business-processes/$processId"
                    params={{ processId: confirmedReplacement.processId }}
                    className="text-primary underline"
                  >
                    {confirmedReplacement.processName}
                  </Link>
                  {afterLink} {t("businessProcesses.publishReplaceRuns")}
                </>
              )
            ) : (
              t(confirmDescriptions[confirm.command])
            )
          }
          confirmLabel={t(
            confirmedReplacement === null
              ? commandLabels[confirm.command]
              : "businessProcesses.publishAndReplace",
          )}
          onOpenChange={(open) => {
            if (!open) {
              setConfirm(null);
            }
          }}
          onConfirm={() => mutation.mutateAsync(confirm)}
        />
      )}
    </>
  );
}

const commandLabels = {
  publish: "businessProcesses.publish",
  disable: "businessProcesses.disable",
  reload: "businessProcesses.reloadDraft",
  overwrite: "businessProcesses.overwriteDraft",
} as const;

const confirmDescriptions = {
  disable: "businessProcesses.disableConfirm",
  reload: "businessProcesses.reloadConfirm",
  overwrite: "businessProcesses.overwriteDraftConfirm",
} as const;

function activeSummary(active: BusinessProcessDetailResponse["activeVersion"]) {
  if (active === null) {
    return null;
  }
  const { processId, processName, versionNumber } = active;
  return { processId, processName, versionNumber };
}
