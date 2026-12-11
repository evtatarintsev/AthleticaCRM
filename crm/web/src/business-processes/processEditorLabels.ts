import {
  BellIcon,
  CalendarCheckIcon,
  CalendarPlusIcon,
  FlagIcon,
  GitBranchIcon,
  ListTodoIcon,
  MailIcon,
  PlayIcon,
  type LucideIcon,
} from "lucide-react";
import {
  BusinessProcessFreezeStateSchema,
  TermPositionSchema,
  type BusinessProcessMembershipState,
  type BusinessProcessComparisonField,
  type BusinessProcessComparisonOperator,
  type BusinessProcessEventType,
  type BusinessProcessNodeType,
  type BusinessProcessTaskAssigneeType,
  type BusinessProcessEmailRecipientType,
  type BusinessProcessTextField,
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

export const membershipStateLabels: Record<BusinessProcessMembershipState, PlainMessageKey> = {
  INACTIVE: "membership.phase.inactive",
  ACTIVE: "businessProcesses.condition.membershipActive",
  CLOSED: "membership.phase.closed",
  REVOKED: "membership.phase.revoked",
};

export const termLabels: Record<keyof typeof TermPositionSchema.enum, PlainMessageKey> = {
  NOT_STARTED: "businessProcesses.condition.term.notStarted",
  IN_TERM: "businessProcesses.condition.term.inTerm",
  EXPIRED: "membership.expired",
};

export const freezeLabels: Record<
  keyof typeof BusinessProcessFreezeStateSchema.enum,
  PlainMessageKey
> = {
  NONE: "businessProcesses.condition.freeze.none",
  SCHEDULED: "businessProcesses.condition.freeze.scheduled",
  ACTIVE: "businessProcesses.condition.freeze.active",
  EXPIRED: "membership.unfreezeReason.EXPIRED",
};

export const blockIcons = {
  start: PlayIcon,
  condition: GitBranchIcon,
  membership_close: CalendarCheckIcon,
  membership_extend: CalendarPlusIcon,
  task_create: ListTodoIcon,
  notification_send: BellIcon,
  email_send: MailIcon,
  end: FlagIcon,
} satisfies Record<BusinessProcessNodeType, LucideIcon>;
