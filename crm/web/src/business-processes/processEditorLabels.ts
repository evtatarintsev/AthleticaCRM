import type {
  BusinessProcessComparisonField,
  BusinessProcessComparisonOperator,
  BusinessProcessEventType,
  BusinessProcessNodeType,
  BusinessProcessTaskAssigneeType,
  BusinessProcessEmailRecipientType,
  BusinessProcessTextField,
} from "@/api/generated/contracts";
import type { PlainMessageKey } from "@/i18n/context";

export const eventLabels: Record<BusinessProcessEventType, PlainMessageKey> = {
  MembershipExpired: "businessProcesses.event.membershipExpired",
};

export const blockLabels: Record<BusinessProcessNodeType, PlainMessageKey> = {
  start: "businessProcesses.block.start",
  condition: "businessProcesses.block.condition",
  membership_close: "businessProcesses.block.membershipClose",
  membership_extend: "businessProcesses.block.membershipExtend",
  task_create: "businessProcesses.block.taskCreate",
  notification_send: "businessProcesses.block.notificationSend",
  email_send: "businessProcesses.block.emailSend",
  end: "businessProcesses.block.end",
};

export const fieldLabels: Record<BusinessProcessComparisonField, PlainMessageKey> = {
  membership_state: "businessProcesses.condition.field.membershipState",
  term_position: "businessProcesses.condition.field.termPosition",
  remaining_sessions: "businessProcesses.condition.field.remainingSessions",
  unlimited: "businessProcesses.condition.field.unlimited",
  freeze_state: "businessProcesses.condition.field.freezeState",
  issuer_present: "businessProcesses.condition.field.issuerPresent",
  issuer_available: "businessProcesses.condition.field.issuerAvailable",
  client_email_present: "businessProcesses.condition.field.clientEmailPresent",
};

export const operatorLabels: Record<BusinessProcessComparisonOperator, PlainMessageKey> = {
  eq: "businessProcesses.condition.operator.eq",
  ne: "businessProcesses.condition.operator.ne",
  lt: "businessProcesses.condition.operator.lt",
  le: "businessProcesses.condition.operator.le",
  gt: "businessProcesses.condition.operator.gt",
  ge: "businessProcesses.condition.operator.ge",
};

export const recipientLabels: Record<
  BusinessProcessTaskAssigneeType | BusinessProcessEmailRecipientType,
  PlainMessageKey
> = {
  unassigned: "businessProcesses.taskUnassigned",
  employee: "businessProcesses.recipient.employee",
  issuer: "businessProcesses.recipient.issuer",
  client_primary_email: "businessProcesses.recipient.clientEmail",
};

export const textFieldLabels: Record<BusinessProcessTextField, PlainMessageKey> = {
  client_name: "businessProcesses.placeholder.clientName",
  membership_name: "businessProcesses.placeholder.membershipName",
  remaining_sessions: "businessProcesses.placeholder.remainingSessions",
  membership_end_date: "businessProcesses.placeholder.membershipEndDate",
};

export const outputLabels = {
  next: "businessProcesses.nextBlock",
  onTrue: "businessProcesses.condition.yes",
  onFalse: "businessProcesses.condition.no",
} as const satisfies Record<string, PlainMessageKey>;
