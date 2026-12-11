import { useId, useRef, useState } from "react";
import type {
  BusinessProcessTextField,
  BusinessProcessTextFragment,
} from "@/api/generated/contracts";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { NativeSelect } from "@/components/ui/native-select";
import { useI18n } from "@/i18n/context";
import { MAX_TEXT_CHARS } from "./processEditorGraph";
import { textFieldLabels } from "./processEditorLabels";

export interface SelectOption<T extends string> {
  readonly value: T;
  readonly label: string;
}

export function DraftSelect<T extends string>({
  label,
  path,
  value,
  options,
  onChange,
  emptyLabel,
  invalid,
}: {
  readonly label: string;
  readonly path?: string;
  readonly value: T | null;
  readonly options: readonly SelectOption<T>[];
  readonly onChange: (value: T | null) => void;
  readonly emptyLabel?: string;
  readonly invalid?: boolean;
}) {
  const { t } = useI18n();
  const id = useId();
  return (
    <div className="space-y-1">
      <label htmlFor={id} className="block text-sm font-medium">
        {label}
      </label>
      <NativeSelect
        id={id}
        data-process-field={path}
        value={value ?? ""}
        aria-invalid={invalid}
        onChange={(event) => {
          onChange(options.find((option) => option.value === event.target.value)?.value ?? null);
        }}
      >
        <option value="">{emptyLabel ?? t("businessProcesses.selectOption")}</option>
        {options.map((option) => (
          <option key={option.value} value={option.value}>
            {option.label}
          </option>
        ))}
      </NativeSelect>
    </div>
  );
}

export function DraftNumber({
  label,
  path,
  value,
  min,
  max,
  onChange,
  hint,
}: {
  readonly label: string;
  readonly path?: string;
  readonly value: number | null;
  readonly min: number;
  readonly max: number;
  readonly onChange: (value: number | null) => void;
  readonly hint?: string;
}) {
  const { t } = useI18n();
  const id = useId();
  const [invalid, setInvalid] = useState<string | null>(null);
  return (
    <div className="space-y-1">
      <label htmlFor={id} className="block text-sm font-medium">
        {label}
      </label>
      <Input
        id={id}
        data-process-field={path}
        type="number"
        min={min}
        max={max}
        step={1}
        value={invalid ?? value ?? ""}
        aria-invalid={invalid !== null}
        aria-describedby={hint !== undefined || invalid !== null ? `${id}-hint` : undefined}
        onChange={({ currentTarget }) => {
          const { value: raw, valueAsNumber, validity } = currentTarget;
          setInvalid(validity.valid ? null : raw);
          onChange(validity.valid && raw !== "" ? valueAsNumber : null);
        }}
      />
      {(hint !== undefined || invalid !== null) && (
        <p
          id={`${id}-hint`}
          className={
            invalid === null ? "text-xs text-muted-foreground" : "text-xs text-destructive"
          }
        >
          {invalid === null ? hint : t("businessProcesses.numberRange", { min, max })}
        </p>
      )}
    </div>
  );
}

type TextPart = BusinessProcessTextFragment & { readonly type: "text" };

/** Сохраняет границы подстановок, давая редактировать текст по обе стороны каждой из них. */
function editableParts(value: readonly BusinessProcessTextFragment[] | null) {
  const parts: (TextPart | BusinessProcessTextField)[] = [];
  let text = "";
  for (const fragment of value ?? []) {
    if (fragment.type === "text") {
      text += fragment.text;
    } else {
      parts.push({ type: "text", text }, fragment.field);
      text = "";
    }
  }
  parts.push({ type: "text", text });
  return parts;
}

function textLength(parts: readonly (TextPart | BusinessProcessTextField)[]) {
  return parts.reduce(
    (total, part) => total + (typeof part === "string" ? 0 : Array.from(part.text).length),
    0,
  );
}

export function DraftText({
  label,
  path,
  value,
  fields,
  onChange,
  singleLine,
  required,
}: {
  readonly label: string;
  readonly path?: string;
  readonly value: readonly BusinessProcessTextFragment[] | null;
  readonly fields: readonly BusinessProcessTextField[];
  readonly onChange: (value: BusinessProcessTextFragment[]) => void;
  readonly singleLine?: boolean;
  readonly required?: boolean;
}) {
  const { t } = useI18n();
  const id = useId();
  const [error, setError] = useState<"length" | "characters" | null>(null);
  const caret = useRef<{ index: number; offset: number; end: number } | null>(null);
  const parts = editableParts(value);
  const Component = singleLine === true ? Input : "textarea";

  function update(next: typeof parts) {
    if (textLength(next) > MAX_TEXT_CHARS) {
      setError("length");
      return;
    }
    const fragments: BusinessProcessTextFragment[] = [];
    for (const part of next) {
      if (typeof part === "string") {
        fragments.push({ type: "field", field: part });
      } else if (part.text !== "") {
        fragments.push(part);
      }
    }
    setError(null);
    onChange(fragments);
  }

  return (
    <fieldset className="min-w-0 space-y-1" aria-describedby={`${id}-hint`}>
      <legend className="text-sm font-medium">{label}</legend>
      {parts.map((part, index) =>
        typeof part === "string" ? (
          <span
            key={index}
            className="inline-flex items-center gap-1 rounded bg-muted py-0.5 pl-2 text-sm"
          >
            {t(textFieldLabels[part])}
            <Button
              type="button"
              size="sm"
              variant="ghost"
              aria-label={t("businessProcesses.removePlaceholder", {
                name: t(textFieldLabels[part]),
              })}
              onClick={() => {
                caret.current = null;
                update(parts.filter((_, position) => position !== index));
              }}
            >
              ×
            </Button>
          </span>
        ) : (
          <Component
            data-process-field={index === 0 ? path : undefined}
            key={index}
            aria-label={
              index === 0
                ? label
                : t("businessProcesses.textContinuation", { label, number: index / 2 + 1 })
            }
            aria-required={required === true && index === 0}
            aria-invalid={error !== null}
            aria-describedby={`${id}-hint`}
            className={
              singleLine === true
                ? undefined
                : "min-h-16 w-full rounded-md border border-input bg-transparent p-2 text-sm focus-visible:outline-ring"
            }
            value={part.text}
            onSelect={(event) => {
              const { selectionStart, selectionEnd } = event.currentTarget;
              caret.current = {
                index,
                offset: selectionStart ?? part.text.length,
                end: selectionEnd ?? part.text.length,
              };
            }}
            onChange={(event) => {
              const text = event.currentTarget.value;
              if (
                text.includes("\0") ||
                (singleLine === true && /[\p{Cc}\p{Zl}\p{Zp}]/u.test(text))
              ) {
                setError("characters");
                return;
              }
              update(
                parts.map((current, position) =>
                  position === index ? { type: "text", text } : current,
                ),
              );
            }}
          />
        ),
      )}
      <p
        id={`${id}-hint`}
        role={error === null ? undefined : "alert"}
        className="text-xs text-muted-foreground"
      >
        {error === "characters"
          ? t("businessProcesses.invalidText")
          : t("businessProcesses.textLimit", { count: textLength(parts), max: MAX_TEXT_CHARS })}
      </p>
      {fields.length > 0 && (
        <DraftSelect
          label={t("businessProcesses.insertPlaceholderIn", { label })}
          value={null}
          options={fields.map((field) => ({ value: field, label: t(textFieldLabels[field]) }))}
          onChange={(field) => {
            if (field === null) {
              return;
            }
            const index = caret.current?.index ?? parts.length - 1;
            const part = parts[index];
            if (part === undefined || typeof part === "string") {
              return;
            }
            const offset = caret.current?.offset ?? part.text.length;
            const end = caret.current?.end ?? offset;
            update([
              ...parts.slice(0, index),
              { type: "text", text: part.text.slice(0, offset) },
              field,
              { type: "text", text: part.text.slice(end) },
              ...parts.slice(index + 1),
            ]);
            caret.current = null;
          }}
        />
      )}
    </fieldset>
  );
}
