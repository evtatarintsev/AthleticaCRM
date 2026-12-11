import { formatMoney } from "./format";
import type {
  AdminAdjustment,
  AdminRetryResult,
  AdminSeedResult,
} from "../api/generated/admin-contracts";
import { apiErrorOf } from "../query/apiFailure";
import { t, targets } from "./text";

export function ErrorNotice({ error }: { readonly error: Error | null }) {
  if (error === null) {
    return null;
  }
  const apiError = apiErrorOf(error);
  let message: string;
  switch (apiError.kind) {
    case "business":
      message =
        apiError.code === "INVALID_REQUEST"
          ? t.invalidRequest
          : apiError.status === 404
            ? t.missing
            : apiError.message === ""
              ? t.forbidden
              : apiError.message;
      break;
    case "contract":
      message = t.badResponse;
      break;
    case "unauthenticated":
      message = t.expired;
      break;
    case "unavailable":
      message = t.unavailable;
      break;
  }
  return (
    <p className="error" role="alert">
      {message}
    </p>
  );
}

export function AdjustmentDetails({
  result,
  actual,
}: {
  readonly result: AdminAdjustment;
  readonly actual: boolean;
}) {
  return (
    <dl>
      <dt>{t.amount}</dt>
      <dd>{formatMoney(result.amount, result.currency)}</dd>
      <dt>{t.description}</dt>
      <dd>{result.description}</dd>
      <dt>{t.before}</dt>
      <dd>{formatMoney(result.before, result.currency)}</dd>
      <dt>{actual ? t.actual : t.after}</dt>
      <dd>{formatMoney(result.after, result.currency)}</dd>
    </dl>
  );
}

export function DemoDetails({ result }: { readonly result: AdminSeedResult }) {
  return (
    <dl>
      <dt>{t.clients}</dt>
      <dd>{result.clients}</dd>
      <dt>{t.groups}</dt>
      <dd>{result.groups}</dd>
      <dt>{t.sessions}</dt>
      <dd>{result.sessions}</dd>
      <dt>{t.sales}</dt>
      <dd>{result.sales}</dd>
    </dl>
  );
}

export function RetryDetails({
  result,
  actual,
}: {
  readonly result: AdminRetryResult;
  readonly actual: boolean;
}) {
  return (
    <dl>
      <dt>{t.scope}</dt>
      <dd>{targets[result.scope]}</dd>
      {result.orgId !== null && (
        <>
          <dt>{t.orgId}</dt>
          <dd>{result.orgId}</dd>
        </>
      )}
      {result.eventId !== null && (
        <>
          <dt>{t.eventId}</dt>
          <dd>{result.eventId}</dd>
        </>
      )}
      <dt>{actual ? t.returned : t.failedCount}</dt>
      <dd>{result.count}</dd>
    </dl>
  );
}
