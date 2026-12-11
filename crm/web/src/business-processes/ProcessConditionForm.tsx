import {
  BusinessProcessFreezeStateSchema,
  BusinessProcessMembershipStateSchema,
  TermPositionSchema,
  type BusinessProcessComparisonValue,
  type BusinessProcessComparisonValueType,
  type BusinessProcessDraftComparison,
  type BusinessProcessDraftCondition,
  type BusinessProcessEventCapabilities,
} from "@/api/generated/contracts";
import { Button } from "@/components/ui/button";
import { useI18n } from "@/i18n/context";
import { DraftNumber, DraftSelect } from "./ProcessFormFields";
import { comparisonIssues, MAX_COMPARISONS, MAX_CONDITION_DEPTH } from "./processEditorGraph";
import {
  fieldLabels,
  operatorLabels,
  membershipStateLabels,
  termLabels,
  freezeLabels,
} from "./processEditorLabels";

type Group = Extract<BusinessProcessDraftCondition, { type: "all" | "any" }>;

function ComparisonValue({
  path,
  type,
  value,
  onChange,
}: {
  readonly path: string;
  readonly type: BusinessProcessComparisonValueType;
  readonly value: BusinessProcessComparisonValue | null;
  readonly onChange: (value: BusinessProcessComparisonValue | null) => void;
}) {
  const { t } = useI18n();
  const label = t("businessProcesses.condition.value");
  switch (type) {
    case "number":
      return (
        <DraftNumber
          path={path}
          label={label}
          value={value?.type === type ? value.value : null}
          min={0}
          max={4294967295}
          onChange={(next) => {
            onChange(next === null ? null : { type, value: next });
          }}
        />
      );
    case "boolean":
      return (
        <DraftSelect
          path={path}
          label={label}
          value={value?.type === type ? String(value.value) : null}
          options={[
            { value: "true", label: t("common.yes") },
            { value: "false", label: t("common.no") },
          ]}
          onChange={(next) => {
            onChange(next === null ? null : { type, value: next === "true" });
          }}
        />
      );
    case "membership_state":
      return (
        <DraftSelect
          path={path}
          label={label}
          value={value?.type === type ? value.value : null}
          options={BusinessProcessMembershipStateSchema.options.map((state) => ({
            value: state,
            label: t(membershipStateLabels[state]),
          }))}
          onChange={(next) => {
            onChange(next === null ? null : { type, value: next });
          }}
        />
      );
    case "term_position":
      return (
        <DraftSelect
          path={path}
          label={label}
          value={value?.type === type ? value.value : null}
          options={TermPositionSchema.options.map((position) => ({
            value: position,
            label: t(termLabels[position]),
          }))}
          onChange={(next) => {
            onChange(next === null ? null : { type, value: next });
          }}
        />
      );
    case "freeze_state":
      return (
        <DraftSelect
          path={path}
          label={label}
          value={value?.type === type ? value.value : null}
          options={BusinessProcessFreezeStateSchema.options.map((state) => ({
            value: state,
            label: t(freezeLabels[state]),
          }))}
          onChange={(next) => {
            onChange(next === null ? null : { type, value: next });
          }}
        />
      );
  }
}

function ComparisonForm({
  path,
  comparison,
  fields,
  onChange,
}: {
  readonly path: string;
  readonly comparison: BusinessProcessDraftComparison;
  readonly fields: BusinessProcessEventCapabilities["comparisonFields"];
  readonly onChange: (comparison: BusinessProcessDraftComparison) => void;
}) {
  const { t } = useI18n();
  const { field, invalidField, invalidOperator, invalidValue } = comparisonIssues(
    comparison,
    fields,
  );

  return (
    <div className="space-y-2">
      <DraftSelect
        path={`${path}.field`}
        label={t("businessProcesses.condition.field")}
        value={field?.field ?? null}
        invalid={invalidField}
        options={fields.map(({ field }) => ({ value: field, label: t(fieldLabels[field]) }))}
        onChange={(next) => {
          onChange({ field: next, operator: null, value: null });
        }}
      />
      {field !== undefined && (
        <>
          <DraftSelect
            path={`${path}.operator`}
            label={t("businessProcesses.condition.operator")}
            value={invalidOperator ? null : comparison.operator}
            invalid={invalidOperator}
            options={field.operators.map((operator) => ({
              value: operator,
              label: t(operatorLabels[operator]),
            }))}
            onChange={(operator) => {
              onChange({ ...comparison, operator });
            }}
          />
          <ComparisonValue
            path={`${path}.value`}
            key={field.field}
            type={field.valueType}
            value={comparison.value}
            onChange={(value) => {
              onChange({ ...comparison, value });
            }}
          />
        </>
      )}
      {(invalidValue || invalidOperator || invalidField) && (
        <p role="alert" className="text-xs text-destructive">
          {t("businessProcesses.condition.invalidComparison")}
        </p>
      )}
    </div>
  );
}

function ConditionGroup({
  path,
  group,
  depth,
  wrappedComparison = false,
  total,
  fields,
  onChange,
}: {
  readonly path: string;
  readonly group: Group;
  readonly wrappedComparison?: boolean;
  readonly depth: number;
  readonly total: number;
  readonly fields: BusinessProcessEventCapabilities["comparisonFields"];
  readonly onChange: (condition: Group) => void;
}) {
  const { t } = useI18n();
  const canAddComparison = depth < MAX_CONDITION_DEPTH && total < MAX_COMPARISONS;
  function replace(index: number, next: BusinessProcessDraftCondition) {
    onChange({
      ...group,
      conditions: group.conditions.map((child, position) => (position === index ? next : child)),
    });
  }

  return (
    <div className="min-w-0 space-y-3">
      <DraftSelect
        label={t("businessProcesses.condition.groupMode")}
        value={group.type}
        options={[
          { value: "all", label: t("businessProcesses.condition.all") },
          { value: "any", label: t("businessProcesses.condition.any") },
        ]}
        onChange={(type) => {
          if (type !== null) {
            onChange({ ...group, type });
          }
        }}
      />
      {group.conditions.map((child, index) => {
        const childPath = wrappedComparison ? path : `${path}.conditions[${String(index)}]`;
        const name = t(
          child.type === "compare"
            ? "businessProcesses.condition.comparisonNumber"
            : "businessProcesses.condition.groupNumber",
          { number: index + 1 },
        );
        return (
          <fieldset key={index} className="min-w-0 space-y-2 rounded-md border p-2">
            <legend className="px-1 text-sm font-medium">{name}</legend>
            {child.type === "compare" ? (
              <ComparisonForm
                path={`${childPath}.comparison`}
                comparison={child.comparison}
                fields={fields}
                onChange={(comparison) => {
                  replace(index, { ...child, comparison });
                }}
              />
            ) : (
              <ConditionGroup
                path={childPath}
                group={child}
                depth={depth + 1}
                total={total}
                fields={fields}
                onChange={(next) => {
                  replace(index, next);
                }}
              />
            )}
            <Button
              type="button"
              variant="ghost"
              size="sm"
              aria-label={t("businessProcesses.removeNamed", { name })}
              onClick={() => {
                onChange({
                  ...group,
                  conditions: group.conditions.filter((_, position) => position !== index),
                });
              }}
            >
              {t("businessProcesses.remove")}
            </Button>
          </fieldset>
        );
      })}
      <div className="flex flex-wrap gap-2">
        <Button
          type="button"
          variant="outline"
          size="sm"
          data-process-field={path}
          disabled={!canAddComparison}
          onClick={() => {
            onChange({
              ...group,
              conditions: [
                ...group.conditions,
                { type: "compare", comparison: { field: null, operator: null, value: null } },
              ],
            });
          }}
        >
          {t("businessProcesses.condition.addComparison")}
        </Button>
        <Button
          type="button"
          variant="outline"
          size="sm"
          disabled={depth >= MAX_CONDITION_DEPTH - 1}
          onClick={() => {
            onChange({
              ...group,
              conditions: [...group.conditions, { type: "all", conditions: [] }],
            });
          }}
        >
          {t("businessProcesses.condition.addGroup")}
        </Button>
      </div>
    </div>
  );
}

export function ProcessConditionForm({
  condition,
  fields,
  total,
  onChange,
}: {
  readonly condition: BusinessProcessDraftCondition | null;
  readonly fields: BusinessProcessEventCapabilities["comparisonFields"];
  readonly total: number;
  readonly onChange: (condition: BusinessProcessDraftCondition) => void;
}) {
  const { t } = useI18n();
  const group: Group =
    condition === null || condition.type === "compare"
      ? { type: "all", conditions: condition === null ? [] : [condition] }
      : condition;
  return (
    <div className="space-y-2">
      <ConditionGroup
        path="condition"
        wrappedComparison={condition?.type === "compare"}
        group={group}
        depth={1}
        fields={fields}
        total={total}
        onChange={onChange}
      />
      <p className="text-xs text-muted-foreground">
        {t("businessProcesses.condition.limits", {
          count: total,
          max: MAX_COMPARISONS,
          depth: MAX_CONDITION_DEPTH,
        })}
      </p>
    </div>
  );
}
