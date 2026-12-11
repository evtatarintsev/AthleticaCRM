import { useQuery } from "@tanstack/react-query";
import { useState, type SubmitEvent } from "react";
import { AdminActionSchema, type AdminAction, type OrgId } from "../api/generated/admin-contracts";
import { adminApi } from "./api";
import { AdjustmentDetails, DemoDetails, ErrorNotice, RetryDetails } from "./common";
import { optionalOrgId } from "./format";
import { actions, t, targets } from "./text";

interface Filters {
  readonly operator?: string | undefined;
  readonly orgId?: OrgId | undefined;
  readonly user?: string | undefined;
  readonly action?: AdminAction | undefined;
}

export function Audit() {
  const [filters, setFilters] = useState<Filters>({});
  const [before, setBefore] = useState<string>();
  const [invalid, setInvalid] = useState(false);
  const entries = useQuery({
    queryKey: ["audit", filters, before],
    queryFn: () => adminApi("platform-admin/audit", { ...filters, before }),
  });
  function filter(event: SubmitEvent<HTMLFormElement>) {
    event.preventDefault();
    const values = new FormData(event.currentTarget);
    const op = values.get("operator");
    const user = values.get("user");
    const org = optionalOrgId(values.get("orgId"));
    const action = AdminActionSchema.safeParse(values.get("action"));
    setInvalid(!org.success);
    if (!org.success) {
      return;
    }
    setBefore(undefined);
    setFilters({
      operator: typeof op === "string" && op.trim() !== "" ? op.trim() : undefined,
      user: typeof user === "string" && user.trim() !== "" ? user.trim() : undefined,
      orgId: org.data,
      action: action.success ? action.data : undefined,
    });
  }
  const last = entries.data?.at(-1)?.id;
  return (
    <>
      <h1>{t.audit}</h1>
      <section className="panel">
        <form className="inline-form filters" onSubmit={filter}>
          <label>
            {t.operator}
            <input name="operator" />
          </label>
          <label>
            {t.orgId}
            <input name="orgId" />
          </label>
          <label>
            {t.userFilter}
            <input name="user" />
          </label>
          <label>
            {t.action}
            <select name="action">
              <option value="">{t.allActions}</option>
              {AdminActionSchema.options.map((action) => (
                <option key={action} value={action}>
                  {actions[action]}
                </option>
              ))}
            </select>
          </label>
          <button>{t.filter}</button>
        </form>
        {invalid && (
          <p className="error" role="alert">
            {t.invalidUuid}
          </p>
        )}
        <ErrorNotice error={entries.error} />
        {entries.isPending && <p role="status">{t.loading}</p>}
        {entries.data?.length === 0 && <p>{t.nothing}</p>}
        {entries.data !== undefined && entries.data.length > 0 && (
          <div className="scroll">
            <table>
              <thead>
                <tr>
                  <th>{t.time}</th>
                  <th>{t.operator}</th>
                  <th>{t.action}</th>
                  <th>{t.target}</th>
                  <th>{t.outcome}</th>
                </tr>
              </thead>
              <tbody>
                {entries.data.map((entry) => (
                  <tr key={entry.id}>
                    <td>
                      <time dateTime={entry.time}>
                        {new Date(entry.time).toLocaleString("ru-RU")}
                      </time>
                    </td>
                    <td>{entry.operator}</td>
                    <td>{actions[entry.action]}</td>
                    <td>
                      {targets[entry.target]}
                      {entry.login !== null && <small>{entry.login}</small>}
                      {entry.orgId !== null && (
                        <small>
                          <a href={`#org/${entry.orgId}`}>{entry.orgId}</a>
                        </small>
                      )}
                      {entry.userId !== null && <small>{entry.userId}</small>}
                      {entry.eventId !== null && <small>{entry.eventId}</small>}
                    </td>
                    <td>
                      {entry.adjustment !== null || entry.demo !== null || entry.retry !== null ? (
                        <details>
                          <summary>{t.success}</summary>
                          {entry.adjustment !== null && (
                            <AdjustmentDetails result={entry.adjustment} actual />
                          )}
                          {entry.demo !== null && <DemoDetails result={entry.demo} />}
                          {entry.retry !== null && <RetryDetails result={entry.retry} actual />}
                        </details>
                      ) : (
                        <>
                          <span className={entry.succeeded ? undefined : "error-text"}>
                            {entry.succeeded ? t.success : t.denied}
                          </span>
                          {entry.reason !== null && <small>{entry.reason}</small>}
                        </>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
        {(before !== undefined || entries.data?.length === 50) && (
          <div className="buttons paging">
            {before !== undefined && (
              <button
                className="secondary"
                type="button"
                onClick={() => {
                  setBefore(undefined);
                }}
              >
                {t.newer}
              </button>
            )}
            {last !== undefined && entries.data?.length === 50 && (
              <button
                className="secondary"
                type="button"
                onClick={() => {
                  setBefore(last);
                }}
              >
                {t.older}
              </button>
            )}
          </div>
        )}
      </section>
    </>
  );
}
