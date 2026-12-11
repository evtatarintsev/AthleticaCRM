import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useState, type ReactNode } from "react";
import type { ApiClient } from "@/api/client";
import type {
  BranchId,
  ClientId,
  MembershipEventSchema,
  MembershipHistoryEntrySchema,
  MembershipId,
  MembershipSchema,
} from "@/api/generated/contracts";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import { SaleSheet } from "@/finance/SaleSheet";
import { FormAlert } from "@/forms/FormAlert";
import { useI18n } from "@/i18n/context";
import { apiErrorMessage } from "@/query/apiErrorMessage";
import { hasPermission, useSession } from "@/query/session";
import { ConfirmDialog } from "@/ui/ConfirmDialog";
import { useActionSheet } from "@/ui/actionSheet";
import { EditSheet, EditSheetBody } from "@/ui/EditSheet";
import { membershipHistoryQuery, membershipsQuery } from "../card/clientCardQueries";
import {
  ClosePendingReasons,
  EndingMark,
  FreezeNote,
  MembershipActivationNote,
  MembershipPill,
  MembershipSessions,
  MembershipSessionsBar,
} from "./MembershipParts";
import { membershipView, type MembershipView } from "./membershipView";
import { ExtendMembershipSheet } from "./ExtendMembership";
import { FreezeMembershipSheet } from "./FreezeMembership";
import { RepayDebtSheet } from "./RepayDebt";

/**
 * Панель абонемента [membership] клиента [clientId] справа поверх карточки клиента: состояние,
 * параметры, история и действия. Панель открыта при [open] и найденном абонементе;
 * закрытие сообщается через [onOpenChange].
 */
export function MembershipSheet({
  membership,
  open,
  api,
  branchId,
  clientId,
  onOpenChange,
}: {
  /** Абонемент панели; `null` — абонемент не выбран или его нет в загруженных данных. */
  readonly membership: MembershipSchema | null;
  readonly open: boolean;
  readonly api: ApiClient;
  readonly branchId: BranchId;
  readonly clientId: ClientId;
  readonly onOpenChange: (open: boolean) => void;
}) {
  return (
    <EditSheet
      open={open && membership !== null}
      onOpenChange={onOpenChange}
      title={membership?.name ?? ""}
      size="md"
    >
      {membership !== null && (
        <MembershipPanel
          key={membership.id}
          membership={membership}
          api={api}
          branchId={branchId}
          clientId={clientId}
        />
      )}
    </EditSheet>
  );
}

/** Действие с подтверждением в панели абонемента. */
type PendingAction = "close" | "revoke" | "unfreeze" | "cancelFreeze";

/** Вложенная панель или подтверждение поверх карточки абонемента; открыто не больше одного. */
type MembershipDialog =
  | { readonly kind: "sale" }
  | { readonly kind: "repay" }
  | { readonly kind: "freeze" }
  | { readonly kind: "extend" }
  | { readonly kind: "confirm" };

/** Маршрут API действия [action]. */
function actionPath(action: PendingAction) {
  switch (action) {
    case "close":
      return "memberships/close" as const;
    case "revoke":
      return "memberships/revoke" as const;
    case "unfreeze":
    case "cancelFreeze":
      return "memberships/unfreeze" as const;
  }
}

/**
 * Содержимое панели абонемента [membership]: пометка состояния, параметры, действия,
 * доступные для состояния («Закрыть», «Заморозить» и «Продлить» — у активного без заморозки, «Разморозить»
 * или «Отменить заморозку» — у активного с действующей или запланированной заморозкой,
 * «Отозвать» — у неактивированного и активного), и история от новых записей к старым.
 */
function MembershipPanel({
  membership,
  api,
  branchId,
  clientId,
}: {
  readonly membership: MembershipSchema;
  readonly api: ApiClient;
  readonly branchId: BranchId;
  readonly clientId: ClientId;
}) {
  const { t } = useI18n();
  const queryClient = useQueryClient();
  const view = membershipView(membership);
  const historyQuery = membershipHistoryQuery(api, branchId, membership.id);
  const { sheet: dialog, open: setDialog, closeOn } = useActionSheet<MembershipDialog>();
  const [shownAction, setShownAction] = useState<PendingAction>("close");
  const [error, setError] = useState<string | null>(null);
  const canClose = membership.state.type === "active";
  const canRevoke = membership.state.type === "active" || membership.state.type === "inactive";
  const freeze = membership.state.type === "active" ? membership.state.freeze : null;
  const canFreeze = membership.state.type === "active" && freeze === null;
  const extendableEnd =
    membership.state.type === "active" && freeze === null ? membership.state.endDate : null;

  const ask = (action: PendingAction) => {
    setError(null);
    setShownAction(action);
    setDialog({ kind: "confirm" });
  };

  const perform = async (action: PendingAction) => {
    const result = await api.call(actionPath(action), { membershipId: membership.id });
    if (!result.ok) {
      setError(apiErrorMessage(t, result.error));
    }
    await Promise.all([
      queryClient.invalidateQueries({
        queryKey: membershipsQuery(api, branchId, clientId).queryKey,
      }),
      queryClient.invalidateQueries({ queryKey: historyQuery.queryKey }),
    ]);
  };

  return (
    <EditSheetBody>
      <MembershipPayment
        membership={membership}
        onOpen={() => {
          setDialog({ kind: "sale" });
        }}
      />
      <SaleSheet
        api={api}
        branchId={branchId}
        saleId={membership.sale.saleId}
        open={dialog?.kind === "sale"}
        onOpenChange={closeOn("sale")}
      />
      <div className="flex flex-wrap items-center gap-2">
        <MembershipPill phase={view.phase} />
        <span className="text-sm">
          <ClosePendingReasons view={view} />
        </span>
      </div>
      {error !== null && <FormAlert message={error} />}
      <MembershipParams membership={membership} view={view} />
      {(canClose || canRevoke) && (
        <div className="flex flex-wrap gap-2">
          {canClose && (
            <Button
              type="button"
              variant="outline"
              aria-label={t("clientCard.membership.closeLabel")}
              onClick={() => {
                ask("close");
              }}
            >
              {t("clientCard.membership.close")}
            </Button>
          )}
          {canClose && (
            <Button
              type="button"
              variant="outline"
              onClick={() => {
                setDialog({ kind: "repay" });
              }}
            >
              {t("membership.repay.action")}
            </Button>
          )}
          {canFreeze && (
            <Button
              type="button"
              variant="outline"
              onClick={() => {
                setDialog({ kind: "freeze" });
              }}
            >
              {t("membership.freeze.action")}
            </Button>
          )}
          {extendableEnd !== null && (
            <Button
              type="button"
              variant="outline"
              onClick={() => {
                setDialog({ kind: "extend" });
              }}
            >
              {t("membership.extend.action")}
            </Button>
          )}
          {freeze !== null && (
            <Button
              type="button"
              variant="outline"
              onClick={() => {
                ask(freeze.status === "SCHEDULED" ? "cancelFreeze" : "unfreeze");
              }}
            >
              {freeze.status === "SCHEDULED"
                ? t("membership.cancelFreeze")
                : t("membership.unfreeze")}
            </Button>
          )}
          {canRevoke && (
            <Button
              type="button"
              variant="outline"
              onClick={() => {
                ask("revoke");
              }}
            >
              {t("membership.revoke")}
            </Button>
          )}
        </div>
      )}
      <MembershipHistory api={api} branchId={branchId} membershipId={membership.id} />
      <RepayDebtSheet
        open={dialog?.kind === "repay"}
        onOpenChange={closeOn("repay")}
        api={api}
        branchId={branchId}
        clientId={clientId}
        membershipId={membership.id}
        remaining={membership.sessionsRemaining}
      />
      <FreezeMembershipSheet
        open={dialog?.kind === "freeze"}
        onOpenChange={closeOn("freeze")}
        api={api}
        branchId={branchId}
        clientId={clientId}
        membership={membership}
      />
      {extendableEnd !== null && (
        <ExtendMembershipSheet
          open={dialog?.kind === "extend"}
          onOpenChange={closeOn("extend")}
          api={api}
          branchId={branchId}
          clientId={clientId}
          membershipId={membership.id}
          endDate={extendableEnd}
        />
      )}
      <ConfirmDialog
        open={dialog?.kind === "confirm"}
        onOpenChange={closeOn("confirm")}
        {...confirmTexts(t, shownAction)}
        onConfirm={() => perform(shownAction)}
      />
    </EditSheetBody>
  );
}

/** Заголовок, текст и кнопка подтверждения действия [action]. */
function confirmTexts(t: ReturnType<typeof useI18n>["t"], action: PendingAction) {
  switch (action) {
    case "close":
      return {
        title: t("membership.closeConfirmTitle"),
        description: t("membership.closeConfirmText"),
        confirmLabel: t("clientCard.membership.close"),
      };
    case "revoke":
      return {
        title: t("membership.revokeConfirmTitle"),
        description: t("membership.revokeConfirmText"),
        confirmLabel: t("membership.revoke"),
      };
    case "unfreeze":
      return {
        title: t("membership.unfreezeConfirmTitle"),
        description: t("membership.unfreezeConfirmText"),
        confirmLabel: t("membership.unfreeze"),
      };
    case "cancelFreeze":
      return {
        title: t("membership.cancelFreezeConfirmTitle"),
        description: t("membership.cancelFreezeConfirmText"),
        confirmLabel: t("membership.cancelFreeze"),
      };
  }
}

/** Параметры абонемента [membership]: режимы, даты, занятия, стоимость; [view] — его вид. */
function MembershipParams({
  membership,
  view,
}: {
  readonly membership: MembershipSchema;
  readonly view: MembershipView;
}) {
  const { t, format } = useI18n();
  const { state } = membership;
  return (
    <dl className="divide-y rounded-lg border bg-card text-sm">
      <Field label={t("membership.issuedOn")}>{format.date(membership.issuedOn)}</Field>
      <Field label={t("membership.groups")}>
        {membership.groups.map((group) => group.name).join(", ")}
      </Field>
      <Field label={t("clients.issue.activationMode")}>
        {t(`membership.activation.${membership.activationMode}`)}
        {view.startDate === null && (
          <span className="block text-muted-foreground">
            <MembershipActivationNote membership={membership} />
          </span>
        )}
      </Field>
      <Field label={t("clients.issue.closeMode")}>
        {t(`membership.close.${membership.closeMode}`)}
      </Field>
      <Field label={t("clientCard.membership.period")}>
        {view.startDate === null || view.endDate === null ? (
          t("membership.durationOnly", {
            duration:
              membership.durationUnit === "DAYS"
                ? t("tariffs.durationDays", { count: membership.durationValue })
                : t("tariffs.durationMonths", { count: membership.durationValue }),
          })
        ) : (
          <>
            {format.date(view.startDate)} —{" "}
            <EndingMark active={view.endingByDate}>{format.date(view.endDate)}</EndingMark>
            {state.type === "active" && state.freeze !== null && (
              <span className="text-muted-foreground"> · {t("membership.freeze.extended")}</span>
            )}
          </>
        )}
      </Field>
      {state.type === "active" && state.freeze !== null && (
        <Field label={t("membership.freeze.field")}>
          <span className="block text-sky-700 dark:text-sky-400">
            <FreezeNote membership={membership} />
          </span>
          <span className="block text-muted-foreground">
            {t("membership.freeze.period", {
              from: format.date(state.freeze.startDate),
              to: format.date(state.freeze.endDate),
              reason: state.freeze.reason,
            })}
          </span>
        </Field>
      )}
      {state.type === "closed" && (
        <Field label={t("membership.closedOn")}>
          {format.date(state.closedOn)} · {t(`membership.closeReason.${state.reason}`)}
        </Field>
      )}
      <Field label={t("clientCard.membership.sessions")}>
        <EndingMark active={view.endingBySessions}>
          <MembershipSessions membership={membership} />
        </EndingMark>
        <MembershipSessionsBar membership={membership} />
      </Field>
      <Field label={t("clientCard.membership.price")}>
        <span className="tabular-nums">{format.money(membership.price)}</span>
      </Field>
    </dl>
  );
}

/** История абонемента [membershipId] от новых записей к старым. */
function MembershipHistory({
  api,
  branchId,
  membershipId,
}: {
  readonly api: ApiClient;
  readonly branchId: BranchId;
  readonly membershipId: MembershipId;
}) {
  const { t } = useI18n();
  const canManageProcesses = hasPermission(useSession(api), "CAN_MANAGE_BUSINESS_PROCESSES");
  const history = useQuery(membershipHistoryQuery(api, branchId, membershipId));
  return (
    <section className="space-y-2">
      <h3 className="text-sm font-medium">{t("membership.history")}</h3>
      {history.isError && <FormAlert message={t("directory.loadError")} />}
      {history.isPending && <Skeleton className="h-16 w-full" />}
      {history.data !== undefined && (
        <ol className="divide-y rounded-lg border bg-card text-sm">
          {history.data.entries.map((entry) => (
            <HistoryEntry key={entry.id} entry={entry} canManageProcesses={canManageProcesses} />
          ))}
        </ol>
      )}
    </section>
  );
}

/** Запись истории [entry]: момент, действие с данными и автор (сотрудник или «Система»). */
function HistoryEntry({
  entry,
  canManageProcesses,
}: {
  readonly entry: MembershipHistoryEntrySchema;
  readonly canManageProcesses: boolean;
}) {
  const { t, format } = useI18n();
  const step = entry.businessProcess;
  return (
    <li className="space-y-0.5 px-4 py-2.5">
      <div className="font-medium">
        <EventText event={entry.event} />
      </div>
      <div className="text-xs text-muted-foreground">
        {format.dateTime(entry.occurredAt)} · {entry.actorName ?? t("membership.history.system")}
      </div>
      {canManageProcesses && step !== null && (
        <Link
          to="/business-processes/runs/$runId"
          params={{ runId: step.runId }}
          search={{ stepId: step.stepId }}
          className="text-primary underline-offset-4 hover:underline"
        >
          {t("membership.history.openProcessStep")}
        </Link>
      )}
    </li>
  );
}

/** Действие истории [event] с его данными. */
function EventText({ event }: { readonly event: MembershipEventSchema }) {
  const { t, format } = useI18n();
  switch (event.type) {
    case "issued":
      return (
        <>
          {t("membership.history.issued", {
            activation: t(`membership.activation.${event.activationMode}`),
            close: t(`membership.close.${event.closeMode}`),
          })}
        </>
      );
    case "activated":
      return (
        <>
          {t("membership.history.activated", {
            reason: t(`membership.activationReason.${event.reason}`),
            from: format.date(event.startDate),
            to: format.date(event.endDate),
          })}
        </>
      );
    case "close_notified":
      return <>{t("membership.history.closeNotified")}</>;
    case "closed":
      return (
        <>
          {t("membership.history.closed", {
            reason: t(`membership.closeReason.${event.reason}`),
          })}
        </>
      );
    case "revoked":
      return <>{t("membership.history.revoked")}</>;
    case "debited":
      return (
        <>
          {event.debtRepayment
            ? t("membership.history.debtRepaid", { date: format.date(event.sessionDate) })
            : t("membership.history.debited", { date: format.date(event.sessionDate) })}
        </>
      );
    case "debit_reversed":
      return <>{t("membership.history.debitReversed", { date: format.date(event.sessionDate) })}</>;
    case "frozen":
      return (
        <>
          {t("membership.history.frozen", {
            from: format.date(event.startDate),
            to: format.date(event.endDate),
            reason: event.reason,
            end: format.date(event.membershipEndDate),
          })}
        </>
      );
    case "extended":
      return (
        <>
          {t("membership.history.extended", {
            from: format.date(event.previousEndDate),
            to: format.date(event.endDate),
            reason: event.reason,
          })}
        </>
      );
    case "unfrozen":
      return (
        <>
          {t("membership.history.unfrozen", {
            from: format.date(event.startDate),
            to: format.date(event.endDate),
            reason: t(`membership.unfreezeReason.${event.reason}`),
            end: format.date(event.membershipEndDate),
          })}
        </>
      );
  }
}

/** Строка сведений панели: подпись [label] и значение. */
function Field({ label, children }: { readonly label: string; readonly children: ReactNode }) {
  return (
    <div className="grid grid-cols-[8rem_1fr] gap-3 px-4 py-2.5">
      <dt className="text-muted-foreground">{label}</dt>
      <dd className="min-w-0">{children}</dd>
    </div>
  );
}

function MembershipPayment({
  membership,
  onOpen,
}: {
  readonly membership: MembershipSchema;
  readonly onOpen: () => void;
}) {
  const { t, format } = useI18n();
  return (
    <div className="space-y-1 rounded-lg border p-3">
      <p className="font-medium">{t(`finance.state.${membership.sale.paymentState}`)}</p>
      <p>
        {t("finance.paid")}: {format.money(membership.sale.paid)} · {t("finance.toPay")}:{" "}
        {format.money(membership.sale.debt)}
      </p>
      <Button type="button" variant="link" className="h-auto p-0" onClick={onOpen}>
        {t("finance.sale")}
      </Button>
    </div>
  );
}
