import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useState, type SubmitEvent } from "react";
import { z } from "zod";
import {
  AdminDemoProfileSchema,
  AdminRetryInputSchema,
  AdminRetryScopeSchema,
  type AdminAdjustment,
  type AdminAdjustmentConfirmation,
  type AdminOrganization,
  type AdminRetryInput,
  type AdminUser,
  type OrgId,
} from "../api/generated/admin-contracts";
import { apiErrorOf } from "../query/apiFailure";
import { adminApi } from "./api";
import { AdjustmentDetails, DemoDetails, ErrorNotice, RetryDetails } from "./common";
import { actions, t, targets } from "./text";

type Direction = "CREDIT" | "DEBIT";

export function BalanceForm({ org }: { readonly org: AdminOrganization }) {
  const client = useQueryClient();
  const [direction, setDirection] = useState<Direction>("CREDIT");
  const [validation, setValidation] = useState("");
  const [pending, setPending] = useState<{
    readonly confirmation: AdminAdjustmentConfirmation;
    readonly result: AdminAdjustment;
  } | null>(null);
  const preview = useMutation({
    mutationFn: (input: { readonly amount: number; readonly description: string }) =>
      adminApi("platform-admin/balance/preview", { orgId: org.id, direction }, input),
    onSuccess: (result, input) => {
      setPending({
        confirmation: {
          ...input,
          key: crypto.randomUUID(),
          currency: result.currency,
          before: result.before,
        },
        result,
      });
    },
  });
  const commit = useMutation({
    mutationFn: (confirmation: AdminAdjustmentConfirmation) =>
      adminApi(
        direction === "CREDIT" ? "platform-admin/balance/credit" : "platform-admin/balance/debit",
        { orgId: org.id },
        confirmation,
      ),
    onSuccess: () => {
      setPending(null);
      void client.invalidateQueries({ queryKey: ["organization", org.id] });
      void client.invalidateQueries({ queryKey: ["organizations"] });
      void client.invalidateQueries({ queryKey: ["stats"] });
    },
  });
  const error = commit.error === null ? null : apiErrorOf(commit.error);
  const stale = error?.kind === "business" && error.code === "ADMIN_BALANCE_CHANGED";
  function submit(event: SubmitEvent<HTMLFormElement>) {
    event.preventDefault();
    commit.reset();
    preview.reset();
    const form = new FormData(event.currentTarget);
    const raw = form.get("amount");
    const amount = Number(raw);
    const description = form.get("description");
    if (
      typeof raw !== "string" ||
      !/^\d+$/.test(raw) ||
      !Number.isSafeInteger(amount) ||
      amount <= 0
    ) {
      setValidation(t.invalidAmount);
      return;
    }
    if (typeof description !== "string" || description.trim() === "") {
      setValidation(t.invalidDescription);
      return;
    }
    setValidation("");
    preview.mutate({ amount, description });
  }
  return (
    <section className="panel">
      <h2>{t.changeBalance}</h2>
      <form className="stack" onSubmit={submit}>
        <fieldset disabled={preview.isPending || pending !== null}>
          <div className="choices">
            <label>
              <input
                type="radio"
                name="direction"
                checked={direction === "CREDIT"}
                onChange={() => {
                  setDirection("CREDIT");
                }}
              />
              {actions.CREDIT}
            </label>
            <label>
              <input
                type="radio"
                name="direction"
                checked={direction === "DEBIT"}
                onChange={() => {
                  setDirection("DEBIT");
                }}
              />
              {actions.DEBIT}
            </label>
          </div>
          <label>
            {t.amount} · {org.currency}
            <input name="amount" inputMode="numeric" />
          </label>
          <label>
            {t.description}
            <textarea name="description" rows={2} maxLength={2000} />
          </label>
          <button>{t.preview}</button>
        </fieldset>
      </form>
      {validation !== "" && (
        <p className="error" role="alert">
          {validation}
        </p>
      )}
      <ErrorNotice error={preview.error ?? commit.error} />
      {pending !== null && (
        <section className="confirmation" aria-label={t.confirm}>
          <h3>
            {actions[direction]} · {org.name}
          </h3>
          <AdjustmentDetails result={pending.result} actual={false} />
          <div className="buttons">
            {stale ? (
              <button
                type="button"
                disabled={preview.isPending}
                onClick={() => {
                  preview.mutate(
                    {
                      amount: pending.confirmation.amount,
                      description: pending.confirmation.description,
                    },
                    {
                      onSuccess: () => {
                        commit.reset();
                      },
                    },
                  );
                }}
              >
                {t.refreshPreview}
              </button>
            ) : (
              <button
                type="button"
                disabled={preview.isPending || commit.isPending}
                onClick={() => {
                  commit.mutate(pending.confirmation);
                }}
              >
                {t.confirm}
              </button>
            )}
            <button
              type="button"
              className="secondary"
              disabled={commit.isPending}
              onClick={() => {
                setPending(null);
                commit.reset();
              }}
            >
              {t.cancel}
            </button>
          </div>
        </section>
      )}
      {commit.data !== undefined && (
        <div role="status">
          <AdjustmentDetails result={commit.data} actual />
        </div>
      )}
    </section>
  );
}

export function DemoForm({ orgId }: { readonly orgId: OrgId }) {
  const [pending, setPending] = useState<{
    readonly profile: z.output<typeof AdminDemoProfileSchema>;
    readonly seed: number;
  } | null>(null);
  const [invalid, setInvalid] = useState(false);
  const fill = useMutation({
    mutationFn: (input: NonNullable<typeof pending>) =>
      adminApi("platform-admin/organization/seed", { orgId }, input),
  });
  function submit(event: SubmitEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    const profile = AdminDemoProfileSchema.safeParse(form.get("profile"));
    const seed = form.get("seed");
    const parsed = z.int32().safeParse(Number(seed));
    if (!profile.success || typeof seed !== "string" || !/^-?\d+$/.test(seed) || !parsed.success) {
      setInvalid(true);
      return;
    }
    setInvalid(false);
    fill.reset();
    setPending({ profile: profile.data, seed: parsed.data });
  }
  return (
    <section className="panel">
      <h2>{t.demo}</h2>
      <form className="stack" onSubmit={submit}>
        <fieldset disabled={pending !== null || fill.isPending}>
          <details>
            <summary>{t.settings}</summary>
            <label>
              {t.size}
              <select name="profile" defaultValue="SMALL">
                <option value="SMALL">small</option>
                <option value="MEDIUM">medium</option>
                <option value="LARGE">large</option>
              </select>
            </label>
            <label>
              {t.seed}
              <input name="seed" defaultValue="1" inputMode="numeric" />
            </label>
          </details>
          <button>{t.fill}</button>
        </fieldset>
      </form>
      {invalid && (
        <p className="error" role="alert">
          {t.seedInvalid}
        </p>
      )}
      {pending !== null && (
        <section className="confirmation">
          <h3>{t.confirmSeed}</h3>
          <p>
            {t.size} {pending.profile.toLowerCase()} · {t.seed} {pending.seed}
          </p>
          <div className="buttons">
            <button
              type="button"
              onClick={() => {
                fill.mutate(pending);
                setPending(null);
              }}
            >
              {t.confirm}
            </button>
            <button
              type="button"
              className="secondary"
              onClick={() => {
                setPending(null);
              }}
            >
              {t.cancel}
            </button>
          </div>
        </section>
      )}
      {fill.isPending && <p role="status">{t.loading}</p>}
      <ErrorNotice error={fill.error} />
      {fill.data !== undefined && (
        <div role="status">
          <DemoDetails result={fill.data} />
        </div>
      )}
    </section>
  );
}

export function PasswordForm() {
  const [error, setError] = useState<Error | null>(null);
  const [validation, setValidation] = useState("");
  const [saved, setSaved] = useState(false);
  const [busy, setBusy] = useState(false);
  const user = useMutation({
    mutationFn: (login: string) => adminApi("platform-admin/user", { login }),
  });
  function search(event: SubmitEvent<HTMLFormElement>) {
    event.preventDefault();
    setError(null);
    setSaved(false);
    setValidation("");
    const login = new FormData(event.currentTarget).get("login");
    if (typeof login === "string") {
      user.mutate(login);
    }
  }
  async function reset(event: SubmitEvent<HTMLFormElement>, account: AdminUser) {
    event.preventDefault();
    const element = event.currentTarget;
    const form = new FormData(element);
    const password = form.get("password");
    const confirmation = form.get("confirmation");
    setError(null);
    setSaved(false);
    if (typeof password !== "string" || password === "") {
      setValidation(t.emptyPassword);
      return;
    }
    if (password !== confirmation) {
      setValidation(t.mismatch);
      return;
    }
    element.reset();
    setValidation("");
    setBusy(true);
    try {
      await adminApi(
        "platform-admin/user/reset-password",
        { userId: account.id, login: account.login },
        { password, confirmation },
      );
      setSaved(true);
    } catch (reason) {
      setError(reason instanceof Error ? reason : new Error(t.unavailable));
    } finally {
      setBusy(false);
    }
  }
  return (
    <>
      <h1>{t.password}</h1>
      <section className="panel narrow">
        <form className="inline-form" onSubmit={search}>
          <label>
            {t.login}
            <input name="login" autoComplete="off" required disabled={busy} />
          </label>
          <button disabled={busy || user.isPending}>{t.search}</button>
        </form>
        <ErrorNotice error={user.error} />
        {user.data !== undefined && (
          <PasswordFields key={user.data.id} account={user.data} busy={busy} onReset={reset} />
        )}
        {validation !== "" && (
          <p className="error" role="alert">
            {validation}
          </p>
        )}
        <ErrorNotice error={error} />
        {saved && <p role="status">{t.updated}</p>}
      </section>
    </>
  );
}

function PasswordFields({
  account,
  busy,
  onReset,
}: {
  readonly account: AdminUser;
  readonly busy: boolean;
  readonly onReset: (event: SubmitEvent<HTMLFormElement>, account: AdminUser) => Promise<void>;
}) {
  return (
    <form className="stack confirmation" onSubmit={(event) => void onReset(event, account)}>
      <h2>{account.login}</h2>
      <p>{account.id}</p>
      <label>
        {t.newPassword}
        <input name="password" type="password" autoComplete="new-password" required />
      </label>
      <label>
        {t.repeatPassword}
        <input name="confirmation" type="password" autoComplete="new-password" required />
      </label>
      <button disabled={busy}>{t.confirm}</button>
    </form>
  );
}

export function RetryForm() {
  const [scope, setScope] = useState<z.output<typeof AdminRetryScopeSchema> | undefined>();
  const [invalid, setInvalid] = useState(false);
  const preview = useMutation({
    mutationFn: (filter: AdminRetryInput) =>
      adminApi("platform-admin/events/preview", undefined, filter),
  });
  const commit = useMutation({
    mutationFn: (input: AdminRetryInput & { readonly confirmation: string }) =>
      adminApi("platform-admin/events/retry", undefined, input),
    onSuccess: () => {
      preview.reset();
    },
  });
  function submit(event: SubmitEvent<HTMLFormElement>) {
    event.preventDefault();
    commit.reset();
    const form = new FormData(event.currentTarget);
    const orgId = form.get("orgId");
    const eventId = form.get("eventId");
    const filter = AdminRetryInputSchema.safeParse({
      scope,
      orgId: orgId === null || orgId === "" ? undefined : orgId,
      eventId: eventId === null || eventId === "" ? undefined : eventId,
    });
    if (!filter.success) {
      setInvalid(true);
      return;
    }
    setInvalid(false);
    preview.mutate(filter.data);
  }
  const pending = preview.data;
  return (
    <>
      <h1>{t.events}</h1>
      <section className="panel narrow">
        <form className="stack" onSubmit={submit}>
          <fieldset disabled={pending !== undefined || preview.isPending}>
            <label>
              {t.scope}
              <select
                value={scope ?? ""}
                required
                onChange={(event) => {
                  const value = AdminRetryScopeSchema.safeParse(event.target.value);
                  setScope(value.success ? value.data : undefined);
                }}
              >
                <option value="">{t.chooseScope}</option>
                <option value="EVENT">{targets.EVENT}</option>
                <option value="ORGANIZATION">{targets.ORGANIZATION}</option>
                <option value="PLATFORM">{targets.PLATFORM}</option>
              </select>
            </label>
            {scope === "EVENT" && (
              <label>
                {t.eventId}
                <input name="eventId" required />
              </label>
            )}
            {scope === "EVENT" && (
              <label>
                {t.optionalOrgId}
                <input name="orgId" />
              </label>
            )}
            {scope === "ORGANIZATION" && (
              <label>
                {t.orgId}
                <input name="orgId" required />
              </label>
            )}
            <button>{t.preview}</button>
          </fieldset>
        </form>
        {invalid && (
          <p className="error" role="alert">
            {t.invalidUuid}
          </p>
        )}
        <ErrorNotice error={preview.error ?? commit.error} />
        {pending !== undefined && (
          <section className="confirmation" aria-label={t.confirm}>
            <RetryDetails result={pending} actual={false} />
            <div className="buttons">
              <button
                type="button"
                disabled={commit.isPending}
                onClick={() => {
                  commit.mutate({
                    scope: pending.scope,
                    orgId: pending.orgId ?? undefined,
                    eventId: pending.eventId ?? undefined,
                    confirmation: pending.confirmation,
                  });
                }}
              >
                {t.confirm}
              </button>
              <button
                type="button"
                className="secondary"
                disabled={commit.isPending}
                onClick={() => {
                  preview.reset();
                  commit.reset();
                }}
              >
                {t.cancel}
              </button>
            </div>
          </section>
        )}
        {commit.data !== undefined && (
          <div role="status">
            <RetryDetails result={commit.data} actual />
          </div>
        )}
      </section>
    </>
  );
}
