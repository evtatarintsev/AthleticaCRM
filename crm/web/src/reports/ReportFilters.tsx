import { useQuery } from "@tanstack/react-query";
import type { ApiClient } from "@/api/client";
import { BranchIdSchema } from "@/api/generated/contracts";
import { NativeSelect } from "@/components/ui/native-select";
import { useI18n } from "@/i18n/context";
import { myBranchesQuery } from "@/query/queries";
import { PeriodCalendar } from "./PeriodCalendar";
import { reportPeriod, useOrgToday, type ReportSearch } from "./reportSearch";

/** Фильтры отчётов: период в календаре и филиал из доступных сотруднику. */
export function ReportFilters({
  api,
  search,
  onSearchChange,
}: {
  readonly api: ApiClient;
  readonly search: ReportSearch;
  readonly onSearchChange: (search: ReportSearch) => void;
}) {
  const { t } = useI18n();
  const branches = useQuery(myBranchesQuery(api)).data?.branches ?? [];
  const today = useOrgToday(api);
  return (
    <div className="flex flex-wrap items-end gap-3">
      <PeriodCalendar
        value={reportPeriod(search, today)}
        today={today}
        onApply={(period) => {
          onSearchChange({ ...search, ...period });
        }}
      />
      {branches.length > 1 && (
        <label className="space-y-1 text-sm">
          <span className="text-muted-foreground block">{t("reports.branch.label")}</span>
          <NativeSelect
            value={search.branch ?? ""}
            onChange={(e) => {
              onSearchChange({ ...search, branch: BranchIdSchema.safeParse(e.target.value).data });
            }}
          >
            <option value="">{t("reports.branch.all")}</option>
            {branches.map((branch) => (
              <option key={branch.id} value={branch.id}>
                {branch.name}
              </option>
            ))}
          </NativeSelect>
        </label>
      )}
    </div>
  );
}
