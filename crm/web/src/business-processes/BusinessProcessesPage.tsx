import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useState } from "react";
import type { ApiClient } from "@/api/client";
import type { BusinessProcessListItem } from "@/api/generated/contracts";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import { FormAlert } from "@/forms/FormAlert";
import { useI18n } from "@/i18n/context";
import { cn } from "@/lib/utils";
import { apiQuery } from "@/query/queries";
import { useSession } from "@/query/session";
import { PageHeader } from "@/ui/PageHeader";
import { ProcessDraftActions } from "./ProcessDraftActions";
import { eventLabels } from "./processEditorLabels";

const PAGE_SIZE = 50;

/** Постраничный список процессов организации для сотрудника с правом управления. */
export function BusinessProcessesPage({ api }: { readonly api: ApiClient }) {
  const { t } = useI18n();
  const branchId = useSession(api).currentBranch.id;
  const [page, setPage] = useState(0);
  const list = useQuery(
    apiQuery(api, branchId, "business-processes/list", { page, pageSize: PAGE_SIZE }),
  );
  const hasNext = list.data !== undefined && (page + 1) * PAGE_SIZE < list.data.total;

  return (
    <section className="max-w-4xl">
      <PageHeader
        title={t("businessProcesses.title")}
        actions={
          <Button asChild variant="outline">
            <Link to="/business-processes/runs">{t("businessProcesses.runHistory")}</Link>
          </Button>
        }
      />
      <ProcessDraftActions api={api} branchId={branchId} />
      {list.isError && <FormAlert message={t("businessProcesses.loadError")} />}
      {list.isPending && <Skeleton className="h-20 w-full" />}
      {list.data?.items.length === 0 && (
        <p className="py-12 text-center text-muted-foreground">{t("businessProcesses.empty")}</p>
      )}
      {list.data !== undefined && list.data.items.length > 0 && (
        <ul className="divide-y rounded-lg border">
          {list.data.items.map((item) => (
            <ProcessRow key={item.id} item={item} />
          ))}
        </ul>
      )}
      {(page > 0 || hasNext) && (
        <div className="mt-3 flex items-center justify-between">
          <Button
            variant="outline"
            size="sm"
            disabled={page === 0}
            onClick={() => {
              setPage(page - 1);
            }}
          >
            {t("audit.prevPage")}
          </Button>
          <span className="text-sm text-muted-foreground">
            {t("audit.page", { page: page + 1 })}
          </span>
          <Button
            variant="outline"
            size="sm"
            disabled={!hasNext}
            onClick={() => {
              setPage(page + 1);
            }}
          >
            {t("audit.nextPage")}
          </Button>
        </div>
      )}
    </section>
  );
}

/** Состояние публикации и наличие правок показываются независимо. */
function ProcessRow({ item }: { readonly item: BusinessProcessListItem }) {
  const { t } = useI18n();
  const version = item.latestVersion;
  const active = version !== null && item.isActive;
  const status =
    version === null
      ? t("businessProcesses.unpublished")
      : active
        ? t("businessProcesses.activeVersion", { version: version.versionNumber })
        : t("businessProcesses.disabled");
  return (
    <li className="flex flex-wrap items-center justify-between gap-3 p-4">
      <div className="min-w-0">
        <h2 className="break-words font-medium">
          <Link
            to="/business-processes/$processId"
            params={{ processId: item.id }}
            className="hover:underline"
          >
            {item.name}
          </Link>
        </h2>
        <p className="text-sm text-muted-foreground">{t(eventLabels[item.eventType])}</p>
      </div>
      <div className="flex flex-wrap gap-2">
        <span
          className={cn(
            "rounded-full px-2 py-0.5 text-xs font-medium",
            active ? "bg-primary/10 text-primary" : "bg-muted text-muted-foreground",
          )}
        >
          {status}
        </span>
        {item.hasUnpublishedChanges && (
          <span className="rounded-full border px-2 py-0.5 text-xs text-muted-foreground">
            {t("businessProcesses.draft")}
          </span>
        )}
      </div>
    </li>
  );
}
