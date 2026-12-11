import type {
  BusinessProcessDraftDefinition,
  BusinessProcessIssue,
} from "@/api/generated/contracts";
import { Button } from "@/components/ui/button";
import { useI18n, type PlainMessageKey } from "@/i18n/context";
import { blockLabels, eventLabels, outputLabels } from "./processEditorLabels";

export interface IssueJump {
  readonly target: BusinessProcessIssue["target"];
}

const issueLabels: Readonly<Record<string, PlainMessageKey>> = {
  BUSINESS_PROCESS_INCOMPLETE: "businessProcesses.issue.required",
  BUSINESS_PROCESS_EMAIL_SUBJECT: "businessProcesses.invalidText",
  BUSINESS_PROCESS_TRANSITION: "businessProcesses.missingTarget",
  BUSINESS_PROCESS_CYCLE: "businessProcesses.issue.cycle",
  BUSINESS_PROCESS_UNREACHABLE: "businessProcesses.issue.unreachable",
  BUSINESS_PROCESS_DRAFT_EMPLOYEE_NOT_FOUND: "businessProcesses.issue.employee",
  BUSINESS_PROCESS_START: "businessProcesses.issue.start",
  BUSINESS_PROCESS_CONDITION: "businessProcesses.condition.invalidComparison",
  BUSINESS_PROCESS_UNSUPPORTED_COMPARISON_FIELD: "businessProcesses.condition.invalidComparison",
  BUSINESS_PROCESS_CONDITION_DEPTH: "businessProcesses.issue.conditionLimit",
  BUSINESS_PROCESS_COMPARISON_LIMIT: "businessProcesses.issue.conditionLimit",
  BUSINESS_PROCESS_TEXT_INVALID: "businessProcesses.invalidText",
  BUSINESS_PROCESS_TEXT_LIMIT: "businessProcesses.issue.textLimit",
  BUSINESS_PROCESS_SIZE_LIMIT: "businessProcesses.definitionSizeLimit",
};

const requiredLabels: Readonly<Record<string, PlainMessageKey>> = {
  assignee: "businessProcesses.issue.assignee",
  condition: "businessProcesses.issue.condition",
  days: "businessProcesses.issue.days",
  description: "businessProcesses.issue.description",
  reason: "businessProcesses.issue.reason",
  recipient: "businessProcesses.issue.recipient",
  subject: "businessProcesses.issue.subject",
  text: "businessProcesses.issue.text",
  title: "businessProcesses.issue.title",
};

export function ProcessIssues({
  definition,
  issues,
  stale,
  onChoose,
}: {
  readonly definition: BusinessProcessDraftDefinition;
  readonly issues: readonly BusinessProcessIssue[];
  readonly stale: boolean;
  readonly onChoose: (jump: IssueJump) => void;
}) {
  const { t } = useI18n();
  return (
    <section className="space-y-2 rounded-lg border p-3">
      <p role="status" className="font-medium">
        {stale
          ? t("businessProcesses.checking")
          : issues.length === 0
            ? t("businessProcesses.valid")
            : t("businessProcesses.issueCount", { count: issues.length })}
      </p>
      <ul className="space-y-1">
        {issues.map(({ code, target }, index) => {
          const node =
            "nodeId" in target
              ? definition.nodes.find(({ id }) => id === target.nodeId)
              : undefined;
          const name =
            node === undefined
              ? null
              : t(
                  node.type === "start"
                    ? eventLabels[definition.eventType]
                    : blockLabels[node.type],
                );
          let detail: string;
          if (target.kind === "output") {
            detail = t("businessProcesses.issue.output", {
              branch: t(outputLabels[target.output]),
              message: t(
                code === "BUSINESS_PROCESS_INCOMPLETE"
                  ? "businessProcesses.unconnected"
                  : code === "BUSINESS_PROCESS_START"
                    ? "businessProcesses.invalidConnection"
                    : (issueLabels[code] ?? "businessProcesses.invalidConnection"),
              ),
            });
          } else if (target.kind === "field" && code === "BUSINESS_PROCESS_INCOMPLETE") {
            detail = t(
              target.path === "recipient" && node?.type === "email_send"
                ? "businessProcesses.issue.emailRecipient"
                : target.path.endsWith(".employeeId")
                  ? "businessProcesses.issue.employee"
                  : (requiredLabels[target.path] ?? "businessProcesses.issue.condition"),
            );
          } else {
            detail = t(issueLabels[code] ?? "businessProcesses.issue.unavailable");
          }
          return (
            <li key={index} className="flex flex-wrap items-center justify-between gap-1 text-sm">
              <span>{name === null ? detail : `${name} · ${detail}`}</span>
              <Button
                type="button"
                size="sm"
                variant="outline"
                disabled={stale}
                aria-label={t("businessProcesses.issue.choose", {
                  detail: name === null ? detail : `${name} · ${detail}`,
                })}
                onClick={() => {
                  onChoose({ target });
                }}
              >
                {t("businessProcesses.issue.open")}
              </Button>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
