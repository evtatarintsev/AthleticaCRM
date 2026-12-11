//! Проекции абонементов — аналог `read/memberships` (`DbMembershipHistoryView`, `DbUnpaidSessionsView.byMembership`)
//! и `read/finance/DbMembershipSalesView`.

use std::collections::HashMap;

use api::generated::models::{
    MembershipEventSchema, MembershipEventSchemaActivated, MembershipEventSchemaCloseNotified,
    MembershipEventSchemaClosed, MembershipEventSchemaDebitReversed, MembershipEventSchemaDebited,
    MembershipEventSchemaExtended, MembershipEventSchemaFrozen, MembershipEventSchemaIssued,
    MembershipEventSchemaRevoked, MembershipEventSchemaUnfrozen, MembershipHistoryBusinessProcess,
    MembershipHistoryEntrySchema, MembershipHistoryResponse, MembershipSaleSchema,
    UnpaidSessionSchema, UnpaidSessionsResponse,
};
use athletica_core::auth::{Actor, EmployeeCtx};
use athletica_core::enums::SalePaymentState;
use athletica_core::errors::AppError;
use athletica_core::ids::{
    BusinessProcessRunId, BusinessProcessStepId, ClientId, EmployeeId, GroupId, MembershipId,
    OrgId, RawUuid, SaleId, SessionId,
};
use athletica_core::money::Money;
use athletica_core::permissions::UserPermission;
use athletica_core::time::{Instant, LocalDate, LocalTime};
use i18n::memberships::MEMBERSHIP_NOT_FOUND;
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use rust_decimal::Decimal;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use sqlx::PgConnection;
use sqlx::types::Json;

/// Проверяет, что абонемент [id] есть в организации [actor]; нет — `MEMBERSHIP_NOT_FOUND`.
async fn ensure_membership(
    actor: Actor<'_>,
    conn: &mut PgConnection,
    id: MembershipId,
) -> Result<(), AppError> {
    let found: Option<i32> =
        sqlx::query_scalar("SELECT 1 FROM memberships WHERE id = $1 AND org_id = $2")
            .bind(id)
            .bind(actor.org_id())
            .fetch_optional(conn)
            .await?;
    athletica_core::ensure!(
        found.is_some(),
        "MEMBERSHIP_NOT_FOUND",
        MEMBERSHIP_NOT_FOUND.get(actor.lang())
    );
    Ok(())
}

/// Строка истории: запись, момент, автор, его имя, вид, данные и связанный запуск со шагом.
type HistoryRow = (
    RawUuid,
    jiff_sqlx::Timestamp,
    Option<EmployeeId>,
    Option<String>,
    String,
    Json<Map<String, Value>>,
    Option<BusinessProcessRunId>,
    Option<BusinessProcessStepId>,
);

/// История абонемента [id] от новых записей к старым (`DbMembershipHistoryView.byMembership`): имя автора —
/// join сотрудника, запись без автора — действие системы; `MEMBERSHIP_NOT_FOUND`, если абонемента нет.
pub async fn history(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    id: MembershipId,
) -> Result<MembershipHistoryResponse, AppError> {
    ensure_membership(Actor::Employee(ctx), conn, id).await?;
    let rows: Vec<HistoryRow> = sqlx::query_as(
        "SELECT e.id, e.occurred_at, e.actor_id, emp.name, e.kind, e.payload, s.run_id, s.id
           FROM membership_events e
           LEFT JOIN employees emp ON emp.id = e.actor_id
           LEFT JOIN business_process_steps s
             ON $3 AND (s.org_id, s.id) = (e.org_id, e.business_process_step_id)
          WHERE e.membership_id = $1 AND e.org_id = $2
          ORDER BY e.occurred_at DESC, e.id DESC",
    )
    .bind(id)
    .bind(ctx.org_id)
    .bind(ctx.has_permission(UserPermission::CanManageBusinessProcesses))
    .fetch_all(conn)
    .await?;
    let entries = rows
        .into_iter()
        .map(
            |(id, occurred_at, actor_id, actor_name, kind, payload, run_id, step_id)| {
                Ok(MembershipHistoryEntrySchema {
                    id,
                    occurred_at: Instant(occurred_at.to_jiff()),
                    actor_id,
                    actor_name,
                    event: event_of(&kind, &payload.0)?,
                    business_process: run_id.zip(step_id).map(|(run_id, step_id)| {
                        MembershipHistoryBusinessProcess { run_id, step_id }
                    }),
                })
            },
        )
        .collect::<Result<_, AppError>>()?;
    Ok(MembershipHistoryResponse { entries })
}

/// Действие истории вида [kind] с данными [payload] (`eventOf`); неизвестный вид — ошибка сервера.
fn event_of(kind: &str, payload: &Map<String, Value>) -> Result<MembershipEventSchema, AppError> {
    Ok(match kind {
        "ISSUED" => MembershipEventSchema::Issued(MembershipEventSchemaIssued {
            activation_mode: field(payload, "activationMode")?,
            activate_on: optional(payload, "activateOn")?,
            activation_deadline: optional(payload, "activationDeadline")?,
            close_mode: field(payload, "closeMode")?,
        }),
        "ACTIVATED" => MembershipEventSchema::Activated(MembershipEventSchemaActivated {
            reason: field(payload, "reason")?,
            start_date: field(payload, "startDate")?,
            end_date: field(payload, "endDate")?,
        }),
        "CLOSE_NOTIFIED" => {
            MembershipEventSchema::CloseNotified(MembershipEventSchemaCloseNotified {})
        }
        "CLOSED" => MembershipEventSchema::Closed(MembershipEventSchemaClosed {
            reason: field(payload, "reason")?,
            closed_on: field(payload, "closedOn")?,
        }),
        "REVOKED" => MembershipEventSchema::Revoked(MembershipEventSchemaRevoked {}),
        "DEBITED" => MembershipEventSchema::Debited(MembershipEventSchemaDebited {
            session_id: field::<SessionId>(payload, "sessionId")?,
            session_date: field(payload, "sessionDate")?,
            debt_repayment: field::<String>(payload, "kind")? == "DEBT",
        }),
        "DEBIT_REVERSED" => {
            MembershipEventSchema::DebitReversed(MembershipEventSchemaDebitReversed {
                session_id: field(payload, "sessionId")?,
                session_date: field(payload, "sessionDate")?,
            })
        }
        "FROZEN" => MembershipEventSchema::Frozen(MembershipEventSchemaFrozen {
            start_date: field(payload, "startDate")?,
            end_date: field(payload, "endDate")?,
            reason: field(payload, "reason")?,
            membership_end_date: field(payload, "membershipEndDate")?,
        }),
        "UNFROZEN" => MembershipEventSchema::Unfrozen(MembershipEventSchemaUnfrozen {
            reason: field(payload, "reason")?,
            start_date: field(payload, "startDate")?,
            end_date: field(payload, "endDate")?,
            membership_end_date: field(payload, "membershipEndDate")?,
        }),
        "EXTENDED" => MembershipEventSchema::Extended(MembershipEventSchemaExtended {
            previous_end_date: field(payload, "previousEndDate")?,
            end_date: field(payload, "endDate")?,
            reason: field(payload, "reason")?,
        }),
        other => {
            return Err(AppError::Internal(anyhow::anyhow!(
                "Неизвестный вид записи истории абонемента: {other}"
            )));
        }
    })
}

/// Обязательное поле [key] данных записи истории.
fn field<T: DeserializeOwned>(payload: &Map<String, Value>, key: &str) -> Result<T, AppError> {
    let value = payload.get(key).cloned().ok_or_else(|| {
        AppError::Internal(anyhow::anyhow!(
            "В записи истории абонемента нет поля {key}"
        ))
    })?;
    serde_json::from_value(value).map_err(|error| AppError::Internal(error.into()))
}

/// Необязательное поле [key] данных записи истории; нет поля — `None`.
fn optional<T: DeserializeOwned>(
    payload: &Map<String, Value>,
    key: &str,
) -> Result<Option<T>, AppError> {
    payload.get(key).map(|_| field(payload, key)).transpose()
}

/// Неоплаченные занятия клиента абонемента [id] в его группах, от старых к новым
/// (`DbUnpaidSessionsView.byMembership`): проведённые с отметкой «пришёл» без действующего списания;
/// `MEMBERSHIP_NOT_FOUND`, если абонемента нет. Филиал не ограничивается, как в Kotlin: группы абонемента
/// задаёт его выдача. Автор [actor] — сотрудник или система: проверка долгов после фоновой активации.
pub async fn unpaid_sessions(
    actor: Actor<'_>,
    conn: &mut PgConnection,
    id: MembershipId,
) -> Result<UnpaidSessionsResponse, AppError> {
    ensure_membership(actor, conn, id).await?;
    let rows: Vec<(SessionId, jiff_sqlx::Date, jiff_sqlx::Time, GroupId, String)> = sqlx::query_as(
        "SELECT s.id, s.date, s.start_time, g.id, g.name
           FROM memberships m
           JOIN session_attendance a ON a.client_id = m.client_id AND a.presence = 'present'
           JOIN sessions s ON s.id = a.session_id AND s.org_id = m.org_id AND s.status = 'completed'
           JOIN membership_groups mg ON mg.membership_id = m.id AND mg.group_id = s.group_id
           JOIN groups g ON g.id = s.group_id
          WHERE m.id = $1 AND m.org_id = $2
            AND NOT EXISTS (SELECT 1 FROM membership_debits d
                             WHERE d.session_id = s.id AND d.client_id = m.client_id
                               AND d.reversed_at IS NULL)
          ORDER BY s.date, s.start_time, s.id",
    )
    .bind(id)
    .bind(actor.org_id())
    .fetch_all(conn)
    .await?;
    let sessions = rows
        .into_iter()
        .map(
            |(session_id, date, start_time, group_id, group_name)| UnpaidSessionSchema {
                session_id,
                date: LocalDate(date.to_jiff()),
                start_time: LocalTime(start_time.to_jiff()),
                group_id,
                group_name,
            },
        )
        .collect();
    Ok(UnpaidSessionsResponse { sessions })
}

/// Абонементы всех организаций, которым по местной дате организации на момент [now] положено действие
/// фонового прохода (`dueMemberships`): активация «с даты» и по крайней дате, снятие закончившейся заморозки,
/// обнаружение истечения и уведомление об исчерпании выдавшему, если он может работать. Правило по свежему
/// состоянию абонемента перепроверяет планировщик.
pub async fn due_memberships(
    conn: &mut PgConnection,
    now: Timestamp,
) -> Result<Vec<(OrgId, MembershipId)>, AppError> {
    Ok(sqlx::query_as(
        "WITH local AS (
             SELECT m.*, ($1::timestamptz AT TIME ZONE o.timezone)::date AS today
               FROM memberships m
               JOIN organizations o ON o.id = m.org_id
              WHERE m.state IN ('INACTIVE', 'ACTIVE')
         )
         SELECT org_id, id FROM local
          WHERE (state = 'INACTIVE' AND activation_mode = 'ON_DATE' AND activate_on <= today)
             OR (state = 'INACTIVE' AND activation_mode = 'ON_FIRST_VISIT' AND activation_deadline <= today)
             OR (state = 'ACTIVE' AND freeze_end < today)
             OR (state = 'ACTIVE' AND end_date < today AND expiration_reported_at IS NULL)
             OR (state = 'ACTIVE' AND close_mode = 'MANUAL' AND sessions_remaining = 0
                 AND end_date >= today AND close_notified_at IS NULL
                 AND EXISTS (SELECT 1 FROM employees e
                              WHERE e.id = issued_by AND e.org_id = local.org_id
                                AND e.user_id IS NOT NULL AND e.blocked_at IS NULL))
          ORDER BY org_id, id",
    )
    .bind(now.to_sqlx())
    .fetch_all(conn)
    .await?)
}

/// Продажа, оплата и долг каждого абонемента клиента [client_id] по идентификатору абонемента
/// (`DbMembershipSalesView.byClient`): оплачено — несторнированные оплаты, долг — остаток счёта долга.
pub async fn sales_by_client(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    client_id: ClientId,
) -> Result<HashMap<MembershipId, MembershipSaleSchema>, AppError> {
    let rows: Vec<(MembershipId, SaleId, Decimal, Decimal)> = sqlx::query_as(
        "SELECT m.id, s.id,
            COALESCE((SELECT -SUM(p.amount) FROM ledger_transactions t JOIN ledger_postings p ON p.transaction_id = t.id
                JOIN ledger_accounts a ON a.id = p.account_id AND a.kind = 'receivable'
                WHERE t.sale_id = s.id AND t.org_id = s.org_id AND t.kind = 'payment'
                AND NOT EXISTS (SELECT 1 FROM ledger_transactions r WHERE r.reverses_id = t.id)), 0),
            GREATEST(COALESCE((SELECT SUM(p.amount) FROM ledger_accounts a JOIN ledger_postings p ON p.account_id = a.id
                WHERE a.sale_id = s.id AND a.org_id = s.org_id AND a.kind = 'receivable'), 0), 0)
         FROM memberships m JOIN sale_items i ON i.id = m.sale_item_id
         JOIN sales s ON s.id = i.sale_id AND s.org_id = m.org_id
         WHERE m.org_id = $1 AND m.client_id = $2 ORDER BY m.id",
    )
    .bind(ctx.org_id)
    .bind(client_id)
    .fetch_all(conn)
    .await?;
    rows.into_iter()
        .map(|(id, sale_id, paid, debt)| {
            let paid = Money::from_db(paid, ctx.currency)?;
            let debt = Money::from_db(debt, ctx.currency)?;
            let payment_state = if debt.is_zero() {
                SalePaymentState::Paid
            } else if paid.is_zero() {
                SalePaymentState::Unpaid
            } else {
                SalePaymentState::Partial
            };
            Ok((
                id,
                MembershipSaleSchema {
                    sale_id,
                    paid,
                    debt,
                    payment_state,
                },
            ))
        })
        .collect()
}
