import type {
  BusinessProcessComparisonValue,
  BusinessProcessDraftCondition,
  BusinessProcessDraftNode,
} from "@/api/generated/contracts";
import type { useI18n } from "@/i18n/context";
import { comparisonCount } from "./processEditorGraph";
import {
  fieldLabels,
  freezeLabels,
  membershipStateLabels,
  operatorLabels,
  recipientLabels,
  termLabels,
} from "./processEditorLabels";

type Translate = ReturnType<typeof useI18n>["t"];

/** Значение сравнения в карточке и в пояснении прогноза. */
export function comparisonValueLabel(value: BusinessProcessComparisonValue, t: Translate): string {
  switch (value.type) {
    case "number":
      return String(value.value);
    case "boolean":
      return t(value.value ? "common.yes" : "common.no");
    case "membership_state":
      return t(membershipStateLabels[value.value]);
    case "term_position":
      return t(termLabels[value.value]);
    case "freeze_state":
      return t(freezeLabels[value.value]);
  }
}

function conditionSummary(condition: BusinessProcessDraftCondition, t: Translate): string | null {
  if (condition.type !== "compare") {
    const [first, ...rest] = condition.conditions;
    if (first === undefined) {
      return null;
    }
    if (rest.length === 0) {
      return conditionSummary(first, t);
    }
    return t("businessProcesses.summaryChecks", {
      mode: t(
        condition.type === "all"
          ? "businessProcesses.condition.all"
          : "businessProcesses.condition.any",
      ),
      count: comparisonCount(condition),
    });
  }
  const { field, operator, value } = condition.comparison;
  return [
    field === null ? null : t(fieldLabels[field]),
    operator === null ? null : t(operatorLabels[operator]),
    value === null ? null : comparisonValueLabel(value, t),
  ]
    .filter(Boolean)
    .join(" ");
}

export function blockSummary(block: BusinessProcessDraftNode, t: Translate): string | null {
  switch (block.type) {
    case "condition":
      return block.condition === null ? null : conditionSummary(block.condition, t);
    case "membership_extend":
      return block.days === null ? null : t("businessProcesses.summaryDays", { days: block.days });
    case "task_create":
      return [
        block.assignee === null ? null : t(recipientLabels[block.assignee.type]),
        block.dueInDays === null
          ? null
          : t("businessProcesses.summaryDays", { days: block.dueInDays }),
      ]
        .filter(Boolean)
        .join(" · ");
    case "notification_send":
    case "email_send":
      return block.recipient === null ? null : t(recipientLabels[block.recipient.type]);
    case "start":
    case "membership_close":
    case "end":
      return null;
  }
}
