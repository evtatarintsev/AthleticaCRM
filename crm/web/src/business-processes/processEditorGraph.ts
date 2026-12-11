import type { Edge } from "@xyflow/react";
import type { ApiClient } from "@/api/client";
import {
  BusinessProcessNodeIdSchema,
  type BusinessProcessDraft,
  type BusinessProcessDraftCondition,
  type BusinessProcessDraftComparison,
  type BusinessProcessEventCapabilities,
  type BusinessProcessDraftNode,
  type BusinessProcessNodeType,
  type BusinessProcessTextFragment,
} from "@/api/generated/contracts";
import { uuidv7 } from "@/lib/uuid";
import { fromProcessCanvas, type ProcessCanvas } from "./processCanvas";
import { outputLabels } from "./processEditorLabels";

export const MAX_NODES = 100;
export const MAX_COMPARISONS = 100;
export const MAX_CONDITION_DEPTH = 5;
export const MAX_TEXT_CHARS = 10_000;
const MAX_DEFINITION_BYTES = 256 * 1024;

export type Output = keyof typeof outputLabels;
type Link = Pick<Edge, "source" | "sourceHandle" | "target">;

export function outputs(type: BusinessProcessNodeType): readonly Output[] {
  if (type === "end") {
    return [];
  }
  return type === "condition" ? ["onTrue", "onFalse"] : ["next"];
}

export function newBlock(type: BusinessProcessNodeType): BusinessProcessDraftNode {
  const id = BusinessProcessNodeIdSchema.parse(uuidv7());
  switch (type) {
    case "start":
    case "membership_close":
      return { id, type, next: null };
    case "end":
      return { id, type };
    case "condition":
      return { id, type, condition: null, onTrue: null, onFalse: null };
    case "membership_extend":
      return { id, type, next: null, days: null, reason: null };
    case "task_create":
      return {
        id,
        type,
        next: null,
        title: null,
        description: [],
        dueInDays: null,
        assignee: null,
      };
    case "notification_send":
      return { id, type, next: null, title: null, text: null, recipient: null };
    case "email_send":
      return { id, type, next: null, subject: null, text: null, recipient: null };
  }
}

/** Проверяет обе ветки от цели, чтобы новое ребро не замкнуло путь к исходному блоку. */
export function canConnect(canvas: ProcessCanvas, link: Link): boolean {
  const source = canvas.nodes.find((node) => node.id === link.source);
  const target = canvas.nodes.find((node) => node.id === link.target);
  if (
    source === undefined ||
    target === undefined ||
    target.type === "start" ||
    !outputs(source.data.block.type).some((output) => output === link.sourceHandle)
  ) {
    return false;
  }

  const pending: string[] = [target.id];
  const visited = new Set<string>();
  for (const id of pending) {
    if (id === link.source) {
      return false;
    }
    if (visited.has(id)) {
      continue;
    }
    visited.add(id);
    for (const edge of canvas.edges) {
      if (edge.source === id) {
        pending.push(edge.target);
      }
    }
  }
  return true;
}

type ComparisonFields = BusinessProcessEventCapabilities["comparisonFields"];

/** Проверяет заполненные настройки сравнения по возможностям события. */
export function comparisonIssues(
  comparison: BusinessProcessDraftComparison,
  fields: ComparisonFields,
) {
  const field = fields.find((item) => item.field === comparison.field);
  const invalidField = field === undefined && comparison.field !== null;
  const invalidOperator =
    comparison.operator !== null && field?.operators.includes(comparison.operator) !== true;
  const invalidValue = comparison.value !== null && comparison.value.type !== field?.valueType;
  return { field, invalidField, invalidOperator, invalidValue };
}

export function hasInvalidComparison(
  condition: BusinessProcessDraftCondition | null,
  fields: ComparisonFields,
): boolean {
  if (condition === null) {
    return false;
  }
  if (condition.type === "compare") {
    const { invalidField, invalidOperator, invalidValue } = comparisonIssues(
      condition.comparison,
      fields,
    );
    return invalidField || invalidOperator || invalidValue;
  }
  return condition.conditions.some((child) => hasInvalidComparison(child, fields));
}

function hasMissingCondition(condition: BusinessProcessDraftCondition | null): boolean {
  if (condition === null) {
    return true;
  }
  if (condition.type === "compare") {
    const { field, operator, value } = condition.comparison;
    return field === null || operator === null || value === null;
  }
  return condition.conditions.length === 0 || condition.conditions.some(hasMissingCondition);
}

function missingText(parts: readonly BusinessProcessTextFragment[] | null): boolean {
  return parts?.some((part) => part.type === "field" || part.text.trim() !== "") !== true;
}

function missingRecipient(
  recipient:
    | { type: "employee"; employeeId: string | null }
    | { type: "issuer" | "client_primary_email" | "unassigned" }
    | null,
): boolean {
  return recipient === null || (recipient.type === "employee" && recipient.employeeId === null);
}

/** Отмечает незаполненные обязательные настройки перед публикацией. */
export function hasMissingSettings(block: BusinessProcessDraftNode): boolean {
  switch (block.type) {
    case "condition":
      return hasMissingCondition(block.condition);
    case "membership_extend":
      return block.days === null || missingText(block.reason);
    case "task_create":
      return (
        missingText(block.title) || block.description === null || missingRecipient(block.assignee)
      );
    case "notification_send":
      return (
        missingText(block.title) || missingText(block.text) || missingRecipient(block.recipient)
      );
    case "email_send":
      return (
        missingText(block.subject) || missingText(block.text) || missingRecipient(block.recipient)
      );
    case "start":
    case "membership_close":
    case "end":
      return false;
  }
}

export function comparisonCount(condition: BusinessProcessDraftCondition | null): number {
  if (condition === null) {
    return 0;
  }
  if (condition.type === "compare") {
    return 1;
  }
  return condition.conditions.reduce((total, child) => total + comparisonCount(child), 0);
}

export function fitsDefinition(canvas: ProcessCanvas): boolean {
  const { definition } = fromProcessCanvas(canvas);
  return new TextEncoder().encode(JSON.stringify(definition)).length <= MAX_DEFINITION_BYTES;
}

/** Сохраняет переходы из связей канвы через ту же команду, что и остальные настройки черновика. */
export function saveProcessCanvas(
  api: ApiClient,
  draft: Pick<BusinessProcessDraft, "id" | "name" | "draftRevision">,
  canvas: ProcessCanvas,
) {
  return api.call("business-processes/save-draft", {
    id: draft.id,
    name: draft.name,
    expectedDraftRevision: draft.draftRevision,
    ...fromProcessCanvas(canvas),
  });
}
