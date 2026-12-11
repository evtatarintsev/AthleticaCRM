import { useQuery } from "@tanstack/react-query";
import { useState, useSyncExternalStore, type SubmitEvent } from "react";
import { OrgIdSchema, type OrgId } from "../api/generated/admin-contracts";
import { adminApi } from "./api";
import { Audit } from "./audit";
import { ErrorNotice } from "./common";
import { formatMoney } from "./format";
import { BalanceForm, DemoForm, PasswordForm, RetryForm } from "./forms";
import { t } from "./text";

function subscribe(onChange: () => void) {
  window.addEventListener("hashchange", onChange);
  return () => {
    window.removeEventListener("hashchange", onChange);
  };
}

export function App() {
  const hash = useSyncExternalStore(subscribe, () => window.location.hash);
  const page = hash.slice(1);
  const orgId = OrgIdSchema.safeParse(page.slice(4));
  const isOrg = page.startsWith("org/") && orgId.success;
  const active = page === "audit" || page === "password" || page === "events" ? page : "";
  return (
    <>
      <header className="top">
        <div className="top-inner">
          <a className="brand" href="#">
            {t.brand}
          </a>
          <span className="product">{t.product}</span>
          <nav aria-label={t.product}>
            <a href="#" aria-current={active === "" ? "page" : undefined}>
              {t.organizations}
            </a>
            <a href="#password" aria-current={active === "password" ? "page" : undefined}>
              {t.password}
            </a>
            <a href="#events" aria-current={active === "events" ? "page" : undefined}>
              {t.events}
            </a>
            <a href="#audit" aria-current={active === "audit" ? "page" : undefined}>
              {t.audit}
            </a>
          </nav>
        </div>
      </header>
      <main>
        {isOrg ? (
          <Organization key={orgId.data} id={orgId.data} />
        ) : page === "password" ? (
          <PasswordForm />
        ) : page === "events" ? (
          <RetryForm />
        ) : page === "audit" ? (
          <Audit />
        ) : (
          <Dashboard key={page} negative={page === "negative"} />
        )}
      </main>
    </>
  );
}

function Dashboard({ negative }: { readonly negative: boolean }) {
  const [query, setQuery] = useState("");
  const stats = useQuery({ queryKey: ["stats"], queryFn: () => adminApi("platform-admin/stats") });
  const orgs = useQuery({
    queryKey: ["organizations", negative, query],
    queryFn: () =>
      adminApi("platform-admin/organizations", { q: query === "" ? undefined : query, negative }),
  });
  function search(event: SubmitEvent<HTMLFormElement>) {
    event.preventDefault();
    const text = new FormData(event.currentTarget).get("q");
    if (typeof text === "string") {
      setQuery(text.trim());
    }
  }
  return (
    <>
      <h1>{t.organizations}</h1>
      <ErrorNotice error={stats.error} />
      <div className="stats">
        <div>
          <span>{t.total}</span>
          <strong>{stats.data?.total ?? t.unspecified}</strong>
        </div>
        <div>
          <span>{t.recent}</span>
          <strong>{stats.data?.recent ?? t.unspecified}</strong>
        </div>
        <a href="#negative" aria-current={negative ? "true" : undefined}>
          <span>{t.negative}</span>
          <strong>{stats.data?.negative ?? t.unspecified}</strong>
        </a>
      </div>
      <section className="panel" aria-label={negative ? t.negative : t.total}>
        <form className="inline-form" onSubmit={search}>
          <label>
            {t.searchOrg}
            <input name="q" type="search" defaultValue={query} />
          </label>
          <button>{t.search}</button>
          {negative && <a href="#">{t.total}</a>}
        </form>
        <ErrorNotice error={orgs.error} />
        {orgs.isPending && <p role="status">{t.loading}</p>}
        {orgs.data?.length === 0 && <p>{t.noOrgs}</p>}
        {orgs.data !== undefined && orgs.data.length > 0 && (
          <div className="scroll">
            <table>
              <thead>
                <tr>
                  <th>{t.org}</th>
                  <th>{t.owner}</th>
                  <th>{t.currency}</th>
                  <th>{t.balance}</th>
                </tr>
              </thead>
              <tbody>
                {orgs.data.map((org) => (
                  <tr key={org.id}>
                    <td>
                      <a href={`#org/${org.id}`}>{org.name}</a>
                      <small>{org.id}</small>
                    </td>
                    <td>{org.ownerLogin ?? t.unspecified}</td>
                    <td>{org.currency}</td>
                    <td>{formatMoney(org.balance, org.currency)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
    </>
  );
}

function Organization({ id }: { readonly id: OrgId }) {
  const query = useQuery({
    queryKey: ["organization", id],
    queryFn: () => adminApi("platform-admin/organization", { orgId: id }),
  });
  const org = query.data;
  return (
    <>
      <a className="back" href="#">
        {t.back}
      </a>
      <ErrorNotice error={query.error} />
      {query.isPending && <p role="status">{t.loading}</p>}
      {org !== undefined && (
        <>
          <div className="org-heading">
            <div>
              <h1>{org.name}</h1>
              <p>
                {org.ownerLogin ?? t.unspecified} · {org.id}
              </p>
            </div>
            <div>
              <span>{t.balance}</span>
              <strong>{formatMoney(org.balance, org.currency)}</strong>
            </div>
          </div>
          <div className="columns">
            <BalanceForm org={org} />
            <DemoForm orgId={org.id} />
          </div>
        </>
      )}
    </>
  );
}
