import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import type { ApiClient } from "@/api/client";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import { FormAlert } from "@/forms/FormAlert";
import { useI18n } from "@/i18n/context";
import { apiQuery } from "@/query/queries";
import { useSession } from "@/query/session";
import { BackLink } from "@/ui/BackLink";
import { PageHeader } from "@/ui/PageHeader";
import { runStateLabels } from "./processRunLabels";

const PAGE_SIZE = 50;

/** Запуски организации, включая ещё не начавшиеся. */
export function BusinessProcessRunHistoryPage({
  api,
  page,
  onPageChange,
}: {
  readonly api: ApiClient;
  readonly page: number;
  readonly onPageChange: (page: number) => void;
}) {
  const { t, format } = useI18n();
  const branchId = useSession(api).currentBranch.id;
  const list = useQuery({
    ...apiQuery(api, branchId, "business-processes/runs/list", { page, pageSize: PAGE_SIZE }),
    refetchInterval: ({ state }) =>
      state.data?.items.some(({ state }) => state === "READY" || state === "WAITING_EMAIL") === true
        ? 5_000
        : false,
  });
  const result = list.isError ? undefined : list.data;
  const hasNext = result !== undefined && (page + 1) * PAGE_SIZE < result.total;

  return (
    <section className="max-w-4xl space-y-3">
      <BackLink link={{ to: "/business-processes" }} />
      <PageHeader title={t("businessProcesses.runHistory")} />
      {list.isPending && <Skeleton className="h-20 w-full" />}
      {list.isError && <FormAlert message={t("businessProcesses.runsLoadError")} />}
      {result?.items.length === 0 && (
        <p className="py-12 text-center text-muted-foreground">{t("businessProcesses.noRuns")}</p>
      )}
      {result !== undefined && result.items.length > 0 && (
        <ul className="divide-y rounded-lg border">
          {result.items.map((run) => (
            <li key={run.id} className="flex flex-wrap items-start justify-between gap-2 p-4">
              <div className="min-w-0">
                <Link
                  to="/business-processes/runs/$runId"
                  params={{ runId: run.id }}
                  className="font-medium break-words hover:underline"
                >
                  {run.processName}
                </Link>
                <p className="text-sm break-words text-muted-foreground">
                  {t("businessProcesses.runVersion", { version: run.version.versionNumber })}
                  {run.source !== null && (
                    <>
                      {" "}
                      · {run.source.membershipName} · {run.source.clientName}
                    </>
                  )}
                </p>
              </div>
              <div className="text-sm">
                <p>
                  {t(
                    run.waitingEmailStatus === "SENT" || run.waitingEmailStatus === "FAILED"
                      ? "businessProcesses.runStatus.emailInProgress"
                      : runStateLabels[run.state],
                  )}
                </p>
                <time dateTime={run.createdAt} className="text-muted-foreground">
                  {format.dateTime(run.createdAt)}
                </time>
              </div>
            </li>
          ))}
        </ul>
      )}
      {(page > 0 || hasNext) && (
        <div className="flex items-center justify-between">
          <Button
            variant="outline"
            size="sm"
            disabled={page === 0}
            onClick={() => {
              onPageChange(page - 1);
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
              onPageChange(page + 1);
            }}
          >
            {t("audit.nextPage")}
          </Button>
        </div>
      )}
    </section>
  );
}
