import { PencilIcon, XIcon } from "lucide-react";
import { useCallback, useRef, useState, type Ref } from "react";
import type { UploadResponse } from "@/api/generated/contracts";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import { useI18n } from "@/i18n/context";
import { previewKind } from "./attachmentKind";
import { FileCard } from "./FileCard";

/** Вложение для показа в списке. */
export interface AttachmentItem {
  /** Стабильный ключ вложения в списке. */
  readonly key: string;
  /** Подпись: имя файла или название документа. */
  readonly name: string;
  /** Файл с подписанной ссылкой; `null` — метаданные ещё загружаются. */
  readonly file: UploadResponse | null;
}

/**
 * Плитка вложения [item]: миниатюра изображения или карточка файла, под ней подпись.
 * [broken] — изображение не загрузилось, показывается карточка; об ошибке загрузки
 * сообщает [onBroken]. Нажатие вызывает [onOpen]; пока файл не загружен, плитка
 * не нажимается. Кнопка удаления есть, только если передан [onRemove]; подпись можно
 * изменить, только если передан [onRename].
 */
export function AttachmentTile({
  item,
  broken,
  buttonRef,
  onOpen,
  onBroken,
  onRemove,
  removeLabel,
  onRename,
  renameLabel,
}: {
  readonly item: AttachmentItem;
  readonly broken: boolean;
  readonly buttonRef: Ref<HTMLButtonElement>;
  readonly onOpen: () => void;
  readonly onBroken: () => void;
  readonly onRemove: (() => void) | undefined;
  readonly removeLabel: string;
  readonly onRename: ((name: string) => Promise<string | null>) | undefined;
  readonly renameLabel: string;
}) {
  const { t } = useI18n();
  const { file, name } = item;
  return (
    <li className="relative flex min-w-0 flex-col gap-1">
      <button
        ref={buttonRef}
        type="button"
        aria-label={t("attachments.open", { name })}
        disabled={file === null}
        onClick={onOpen}
        className="aspect-square w-full overflow-hidden rounded-md border bg-muted outline-none hover:opacity-90 focus-visible:ring-[3px] focus-visible:ring-ring/50 disabled:cursor-default"
      >
        {file === null ? (
          <Skeleton className="size-full rounded-none" />
        ) : !broken && previewKind(file.contentType) === "image" ? (
          <img
            src={file.url}
            alt=""
            loading="lazy"
            decoding="async"
            onError={onBroken}
            className="size-full object-cover"
          />
        ) : (
          <FileCard name={name} file={file} variant="tile" />
        )}
      </button>
      {onRename === undefined ? (
        <span className="text-xs wrap-anywhere">{name}</span>
      ) : (
        <EditableName name={name} onRename={onRename} label={renameLabel} />
      )}
      {onRemove !== undefined && (
        <Button
          type="button"
          variant="secondary"
          size="icon-xs"
          aria-label={removeLabel}
          onClick={onRemove}
          className="absolute top-1 right-1 shadow-xs"
        >
          <XIcon aria-hidden />
        </Button>
      )}
    </li>
  );
}

/** Подгоняет высоту поля [node] под его текст. */
function fitHeight(node: HTMLTextAreaElement) {
  node.style.height = "auto";
  node.style.height = `${String(node.scrollHeight)}px`;
}

/**
 * Подпись [name], которую можно изменить на месте: нажатие на подпись или карандаш открывает
 * поле с выделенным текстом. Enter и потеря фокуса сохраняют через [onRename], Esc отменяет;
 * пустое или неизменённое название закрывает поле без вызова. [onRename] возвращает текст
 * ошибки или `null` при успехе. [label] — доступное имя кнопки и поля.
 */
function EditableName({
  name,
  onRename,
  label,
}: {
  readonly name: string;
  readonly onRename: (name: string) => Promise<string | null>;
  readonly label: string;
}) {
  const [draft, setDraft] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const field = useRef<HTMLTextAreaElement | null>(null);
  const cancelled = useRef(false);
  const attachField = useCallback((node: HTMLTextAreaElement | null) => {
    field.current = node;
    if (node !== null) {
      fitHeight(node);
      node.focus();
      node.select();
    }
  }, []);

  const close = () => {
    setDraft(null);
    setError(null);
  };

  const save = async () => {
    if (draft === null || saving || cancelled.current) {
      return;
    }
    const next = draft.trim();
    if (next === "" || next === name) {
      close();
      return;
    }
    setSaving(true);
    const failure = await onRename(next);
    setSaving(false);
    if (failure === null) {
      close();
      return;
    }
    setError(failure);
    field.current?.focus();
  };

  if (draft === null) {
    return (
      <button
        type="button"
        aria-label={label}
        onClick={() => {
          cancelled.current = false;
          setDraft(name);
        }}
        className="group flex items-start gap-1 rounded-sm text-left text-xs outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50"
      >
        <span className="min-w-0 wrap-anywhere">{name}</span>
        <PencilIcon
          aria-hidden
          className="mt-px size-3 shrink-0 text-muted-foreground/60 group-hover:text-foreground group-focus-visible:text-foreground"
        />
      </button>
    );
  }

  return (
    <div className="flex flex-col gap-1">
      <textarea
        ref={attachField}
        rows={1}
        value={draft}
        disabled={saving}
        aria-label={label}
        aria-invalid={error !== null}
        onChange={(event) => {
          setDraft(event.target.value);
          fitHeight(event.target);
        }}
        onKeyDown={(event) => {
          if (event.key === "Enter" && !event.shiftKey) {
            event.preventDefault();
            void save();
          }
          if (event.key === "Escape") {
            event.preventDefault();
            event.stopPropagation();
            cancelled.current = true;
            close();
          }
        }}
        onBlur={() => {
          void save();
        }}
        className="w-full resize-none overflow-hidden rounded-sm border bg-background px-1 py-0.5 text-xs wrap-anywhere outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50 disabled:opacity-60 aria-invalid:border-destructive"
      />
      {error !== null && (
        <p role="alert" className="text-xs text-destructive">
          {error}
        </p>
      )}
    </div>
  );
}
