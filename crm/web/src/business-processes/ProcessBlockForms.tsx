import { useQuery } from "@tanstack/react-query";
import type { ApiClient } from "@/api/client";
import {
  BusinessProcessDraftEmailRecipientSchema,
  BusinessProcessDraftNotificationRecipientSchema,
  BusinessProcessDraftTaskAssigneeSchema,
  type BranchId,
  type BusinessProcessDraftNode,
  type BusinessProcessDraftNodeEmailSend,
  type BusinessProcessDraftNodeMembershipExtend,
  type BusinessProcessDraftNodeNotificationSend,
  type BusinessProcessDraftNodeTaskCreate,
  type BusinessProcessEmailRecipientType,
  type BusinessProcessEventCapabilities,
  type BusinessProcessTaskAssigneeType,
  type EmployeeId,
  type EmployeeListResponse,
} from "@/api/generated/contracts";
import { useI18n } from "@/i18n/context";
import { apiQuery } from "@/query/queries";
import { ProcessConditionForm } from "./ProcessConditionForm";
import { DraftNumber, DraftSelect, DraftText } from "./ProcessFormFields";
import { eventLabels, recipientLabels } from "./processEditorLabels";

interface FormContext {
  readonly api: ApiClient;
  readonly branchId: BranchId;
  readonly capabilities: BusinessProcessEventCapabilities;
}

type FormProps<Block> = FormContext & {
  readonly block: Block;
  readonly onChange: (block: Block) => void;
};

type RecipientKind = BusinessProcessTaskAssigneeType | BusinessProcessEmailRecipientType;
type Recipient =
  | { readonly type: RecipientKind }
  | { readonly type: "employee"; readonly employeeId: EmployeeId | null };

/** Добавляет контакты к совпадающим именам, а при совпадении контактов использует ID. */
function employeeOptions({ employees }: EmployeeListResponse) {
  const names = new Map<string, number>();
  const labels = new Map<string, number>();
  const options = employees.map(({ id, name, email, phoneNo }) => {
    const contacts = [email, phoneNo].filter((value) => value !== null && value.trim() !== "");
    const label = [name, ...contacts].join(" · ");
    names.set(name, (names.get(name) ?? 0) + 1);
    labels.set(label, (labels.get(label) ?? 0) + 1);
    return { id, name, label };
  });

  return options.map(({ id, name, label }) => ({
    value: id,
    label:
      names.get(name) === 1
        ? name
        : label !== name && labels.get(label) === 1
          ? label
          : `${label} · ${id}`,
  }));
}

function EmployeeSelect({
  api,
  branchId,
  path,
  value,
  onChange,
}: Pick<FormContext, "api" | "branchId"> & {
  readonly path: string;
  readonly value: EmployeeId | null;
  readonly onChange: (id: EmployeeId | null) => void;
}) {
  const { t } = useI18n();
  const employees = useQuery({
    ...apiQuery(api, branchId, "employees/list"),
    select: employeeOptions,
  });
  const options = employees.data ?? [];
  const hasSelected = options.some((option) => option.value === value);
  return (
    <>
      <DraftSelect
        path={path}
        label={t("businessProcesses.recipient.employee")}
        value={value}
        options={
          value !== null && !hasSelected
            ? [...options, { value, label: t("businessProcesses.selectedEmployee") }]
            : options
        }
        onChange={onChange}
      />
      {employees.isError && (
        <p role="alert" className="text-xs text-destructive">
          {t("businessProcesses.employeeLoadError")}
        </p>
      )}
    </>
  );
}

function RecipientSelect({
  api,
  branchId,
  path,
  label,
  value,
  kinds,
  onChange,
}: Pick<FormContext, "api" | "branchId"> & {
  readonly label: string;
  readonly path: string;
  readonly value: Recipient | null;
  readonly kinds: readonly RecipientKind[];
  readonly onChange: (value: Recipient | null) => void;
}) {
  const { t } = useI18n();
  return (
    <>
      <DraftSelect
        path={path}
        label={label}
        value={value?.type ?? null}
        options={kinds.map((kind) => ({ value: kind, label: t(recipientLabels[kind]) }))}
        onChange={(kind) => {
          if (kind === null) {
            onChange(null);
          } else {
            onChange(kind === "employee" ? { type: kind, employeeId: null } : { type: kind });
          }
        }}
      />
      {value?.type === "employee" && "employeeId" in value && (
        <EmployeeSelect
          path={`${path}.employeeId`}
          api={api}
          branchId={branchId}
          value={value.employeeId}
          onChange={(employeeId) => {
            onChange({ type: "employee", employeeId });
          }}
        />
      )}
    </>
  );
}

function StartForm({ capabilities }: { readonly capabilities: BusinessProcessEventCapabilities }) {
  const { t } = useI18n();
  return (
    <dl className="text-sm">
      <dt className="font-medium">{t("businessProcesses.event")}</dt>
      <dd>{t(eventLabels[capabilities.eventType])}</dd>
    </dl>
  );
}

function MembershipCloseForm() {
  const { t } = useI18n();
  return <p className="text-sm text-muted-foreground">{t("businessProcesses.closeHint")}</p>;
}

function MembershipExtendForm({
  block,
  capabilities,
  onChange,
}: FormProps<BusinessProcessDraftNodeMembershipExtend>) {
  const { t } = useI18n();
  return (
    <>
      <DraftNumber
        path="days"
        label={t("businessProcesses.extendDays")}
        value={block.days}
        min={1}
        max={2147483647}
        hint={t("businessProcesses.extendDaysHint")}
        onChange={(days) => {
          onChange({ ...block, days });
        }}
      />
      <DraftText
        path="reason"
        label={t("businessProcesses.extendReason")}
        value={block.reason}
        required
        fields={capabilities.textFields}
        onChange={(reason) => {
          onChange({ ...block, reason });
        }}
      />
    </>
  );
}

function TaskCreateForm({
  block,
  capabilities,
  api,
  branchId,
  onChange,
}: FormProps<BusinessProcessDraftNodeTaskCreate>) {
  const { t } = useI18n();
  return (
    <>
      <DraftText
        path="title"
        label={t("businessProcesses.taskTitle")}
        value={block.title}
        required
        fields={capabilities.textFields}
        onChange={(title) => {
          onChange({ ...block, title });
        }}
      />
      <DraftText
        path="description"
        label={t("businessProcesses.taskDescription")}
        value={block.description}
        fields={capabilities.textFields}
        onChange={(description) => {
          onChange({ ...block, description });
        }}
      />
      <DraftNumber
        path="dueInDays"
        label={t("businessProcesses.taskDueDays")}
        value={block.dueInDays}
        min={0}
        max={4294967295}
        onChange={(dueInDays) => {
          onChange({ ...block, dueInDays });
        }}
      />
      <RecipientSelect
        api={api}
        branchId={branchId}
        path="assignee"
        label={t("businessProcesses.taskAssignee")}
        kinds={capabilities.taskAssignees}
        value={block.assignee}
        onChange={(value) => {
          onChange({
            ...block,
            assignee: BusinessProcessDraftTaskAssigneeSchema.nullable().parse(value),
          });
        }}
      />
    </>
  );
}

function NotificationSendForm({
  block,
  capabilities,
  api,
  branchId,
  onChange,
}: FormProps<BusinessProcessDraftNodeNotificationSend>) {
  const { t } = useI18n();
  return (
    <>
      <RecipientSelect
        api={api}
        branchId={branchId}
        path="recipient"
        label={t("businessProcesses.recipient")}
        kinds={capabilities.notificationRecipients}
        value={block.recipient}
        onChange={(value) => {
          onChange({
            ...block,
            recipient: BusinessProcessDraftNotificationRecipientSchema.nullable().parse(value),
          });
        }}
      />
      <DraftText
        path="title"
        label={t("businessProcesses.notificationTitle")}
        value={block.title}
        required
        fields={capabilities.textFields}
        onChange={(title) => {
          onChange({ ...block, title });
        }}
      />
      <DraftText
        path="text"
        label={t("businessProcesses.messageText")}
        value={block.text}
        required
        fields={capabilities.textFields}
        onChange={(text) => {
          onChange({ ...block, text });
        }}
      />
    </>
  );
}

function EmailSendForm({
  block,
  capabilities,
  api,
  branchId,
  onChange,
}: FormProps<BusinessProcessDraftNodeEmailSend>) {
  const { t } = useI18n();
  return (
    <>
      <RecipientSelect
        api={api}
        branchId={branchId}
        path="recipient"
        label={t("businessProcesses.recipient")}
        kinds={capabilities.emailRecipients}
        value={block.recipient}
        onChange={(value) => {
          onChange({
            ...block,
            recipient: BusinessProcessDraftEmailRecipientSchema.nullable().parse(value),
          });
        }}
      />
      <DraftText
        path="subject"
        label={t("businessProcesses.emailSubject")}
        value={block.subject}
        required
        fields={capabilities.textFields}
        singleLine
        onChange={(subject) => {
          onChange({ ...block, subject });
        }}
      />
      <DraftText
        path="text"
        label={t("businessProcesses.messageText")}
        value={block.text}
        required
        fields={capabilities.textFields}
        onChange={(text) => {
          onChange({ ...block, text });
        }}
      />
    </>
  );
}

function EndForm() {
  const { t } = useI18n();
  return <p className="text-sm text-muted-foreground">{t("businessProcesses.endHint")}</p>;
}

export function ProcessBlockForm({
  block,
  onChange,
  totalComparisons,
  ...context
}: FormProps<BusinessProcessDraftNode> & { readonly totalComparisons: number }) {
  switch (block.type) {
    case "start":
      return <StartForm capabilities={context.capabilities} />;
    case "condition":
      return (
        <ProcessConditionForm
          condition={block.condition}
          fields={context.capabilities.comparisonFields}
          total={totalComparisons}
          onChange={(condition) => {
            onChange({ ...block, condition });
          }}
        />
      );
    case "membership_close":
      return <MembershipCloseForm />;
    case "membership_extend":
      return <MembershipExtendForm {...context} block={block} onChange={onChange} />;
    case "task_create":
      return <TaskCreateForm {...context} block={block} onChange={onChange} />;
    case "notification_send":
      return <NotificationSendForm {...context} block={block} onChange={onChange} />;
    case "email_send":
      return <EmailSendForm {...context} block={block} onChange={onChange} />;
    case "end":
      return <EndForm />;
  }
}
