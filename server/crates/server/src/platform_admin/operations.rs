//! Подтверждения и транзакции пяти действий оператора.

use api::generated::models::*;
use athletica_core::errors::AppError;
use athletica_core::ids::{OrgId, UserId};
use athletica_core::lang::Lang;
use athletica_core::money::{Currency, Money};
use athletica_core::values::kotlin_trim;
use base64ct::{Base64UrlUnpadded, Encoding};
use domain::events::outbox;
use domain::org_balance;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use sqlx::{PgPool, Postgres, Transaction, types::Json};

use crate::demo::{self, DemoProfile, DemoRandom};

use super::Admin;
use super::audit::{self, Attempt, Detail, Target};

/// Граница представления numeric(12,2) в журнале баланса.
const MAX_MINOR_UNITS: u64 = 999_999_999_999;

/// Провести действие только вместе с аудитом. Отдельная запись отказа ждёт окончания отката.
async fn transaction<T>(
    db: &PgPool,
    work: impl AsyncFnOnce(&mut Transaction<'_, Postgres>) -> Result<T, AppError>,
) -> Result<T, AppError> {
    let mut tx = db.begin().await?;
    match work(&mut tx).await {
        Ok(result) => {
            tx.commit().await?;
            Ok(result)
        }
        Err(error) => {
            tx.rollback().await?;
            Err(error)
        }
    }
}

/// Сумма из формы в минимальных единицах, со знаком по выбранной операции.
fn signed_amount(
    amount: i64,
    currency: Currency,
    direction: AdminDirection,
) -> Result<i64, AppError> {
    athletica_core::ensure!(
        amount > 0,
        "ADMIN_AMOUNT_INVALID",
        "Введите положительную целую сумму"
    );
    let minor = amount
        .checked_mul(10_i64.pow(currency.fraction_digits()))
        .filter(|value| value.unsigned_abs() <= MAX_MINOR_UNITS)
        .ok_or_else(|| AppError::domain("ADMIN_AMOUNT_RANGE", "Сумма вне допустимого диапазона"))?;
    Ok(match direction {
        AdminDirection::Credit => minor,
        AdminDirection::Debit => -minor,
    })
}

/// Проверяет входные значения и вычисляет ожидаемый результат корректировки.
fn adjustment(
    currency: Currency,
    direction: AdminDirection,
    amount: i64,
    description: String,
    before: String,
) -> Result<AdminAdjustment, AppError> {
    athletica_core::ensure!(
        !kotlin_trim(&description).is_empty(),
        "BALANCE_DESCRIPTION_REQUIRED",
        "Укажите описание операции"
    );
    let minor = signed_amount(amount, currency, direction)?;
    let after = before
        .parse::<i64>()
        .ok()
        .and_then(|value| value.checked_add(minor))
        .filter(|value| value.unsigned_abs() <= MAX_MINOR_UNITS)
        .ok_or_else(|| {
            AppError::domain(
                "ADMIN_AMOUNT_RANGE",
                "Итоговый баланс вне допустимого диапазона",
            )
        })?;
    Ok(AdminAdjustment {
        currency,
        amount: minor.to_string(),
        description,
        before,
        after: after.to_string(),
    })
}

impl Admin {
    /// Вычисляет предварительный итог по текущему остатку.
    pub(super) async fn preview_balance(
        &self,
        org_id: OrgId,
        direction: AdminDirection,
        body: AdminAdjustmentInput,
    ) -> Result<AdminAdjustment, AppError> {
        let mut conn = self.db.acquire().await?;
        let org = read::platform_admin::organization(&mut conn, org_id).await?;
        adjustment(
            org.currency,
            direction,
            body.amount,
            body.description,
            org.balance,
        )
    }

    /// Проверяет повтор и устаревание под блокировками ключа и баланса.
    pub(super) async fn adjust(
        &self,
        attempt: &Attempt,
        org_id: OrgId,
        direction: AdminDirection,
        body: AdminAdjustmentConfirmation,
    ) -> Result<AdminAdjustment, AppError> {
        let target = Target::scope(AdminTargetKind::Organization, Some(org_id), None);
        let expected = adjustment(
            body.currency,
            direction,
            body.amount,
            body.description,
            body.before,
        )?;
        transaction(&self.db, async |tx| {
            sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1), hashtext($2::text))")
                .bind(format!("platform_admin:{}", attempt.operator))
                .bind(body.key)
                .execute(&mut **tx)
                .await?;
            let saved: Option<(Option<OrgId>, Json<AdminAction>, Json<AdminAdjustment>)> =
                sqlx::query_as(
                    "SELECT org_id, action, details->'adjustment' FROM platform_admin_audit
                     WHERE operator = $1 AND operation_key = $2",
                )
                .bind(&attempt.operator)
                .bind(body.key)
                .fetch_optional(&mut **tx)
                .await?;
            if let Some((saved_org, Json(action), Json(saved))) = saved {
                athletica_core::ensure!(
                    saved_org == Some(org_id) && action == attempt.action && saved == expected,
                    "ADMIN_KEY_CONFLICT",
                    "Ключ подтверждения уже использован для другой операции"
                );
                return Ok(saved);
            }

            org_balance::lock(tx, org_id).await?;
            let org = read::platform_admin::organization(tx, org_id).await?;
            athletica_core::ensure!(
                org.currency == expected.currency && org.balance == expected.before,
                "ADMIN_BALANCE_CHANGED",
                "Баланс изменился. Обновите предварительный итог"
            );
            let ctx = domain::org::system_ctx(tx, org_id).await?;
            let minor = signed_amount(body.amount, org.currency, direction)?;
            let after = org_balance::adjust(
                &ctx,
                tx,
                Money::new(minor, org.currency),
                &expected.description,
            )
            .await?;
            let result = AdminAdjustment {
                after: after.minor_units.to_string(),
                ..expected
            };
            audit::write(
                tx,
                attempt,
                &target,
                self.clock.now(),
                None,
                Some(Detail::Adjustment(&result)),
                Some(body.key),
            )
            .await?;
            Ok(result)
        })
        .await
    }

    /// Наполняет пустую организацию в одной транзакции.
    pub(super) async fn fill_demo(
        &self,
        attempt: &Attempt,
        org_id: OrgId,
        body: AdminSeedInput,
    ) -> Result<AdminSeedResult, AppError> {
        let target = Target::scope(AdminTargetKind::Organization, Some(org_id), None);
        let profile = match body.profile.unwrap_or(AdminDemoProfile::Small) {
            AdminDemoProfile::Small => DemoProfile::Small,
            AdminDemoProfile::Medium => DemoProfile::Medium,
            AdminDemoProfile::Large => DemoProfile::Large,
        };
        transaction(&self.db, async |tx| {
            let ctx = demo::owner_ctx(tx, org_id, Lang::Ru).await?;
            let today = domain::org::today(&ctx, tx, self.clock.now()).await?;
            let mut random = DemoRandom::new(i64::from(body.seed.unwrap_or(1)));
            let summary =
                demo::fill(&ctx, tx, self.clock.as_ref(), profile, &mut random, today).await?;
            let result = AdminSeedResult {
                clients: summary.clients,
                groups: summary.groups,
                sessions: summary.sessions,
                sales: summary.sales,
            };
            audit::write(
                tx,
                attempt,
                &target,
                self.clock.now(),
                None,
                Some(Detail::Demo(&result)),
                None,
            )
            .await?;
            Ok(result)
        })
        .await
    }

    /// Сброс по точному логину выбранной записи без изменения её действующих сессий.
    pub(super) async fn change_password(
        &self,
        attempt: &Attempt,
        user_id: UserId,
        login: &str,
        body: AdminPasswordInput,
    ) -> Result<(), AppError> {
        transaction(&self.db, async |tx| {
            let user = read::platform_admin::user(tx, login).await?;
            athletica_core::ensure!(
                user.id == user_id,
                "ADMIN_USER_CHANGED",
                "Выбранная учётная запись изменилась"
            );
            let target = Target::user(Some(user.id), Some(user.login));
            let _ = attempt.target.set(target.clone());
            athletica_core::ensure!(
                !body.password.is_empty(),
                "ADMIN_PASSWORD_EMPTY",
                "Пароль не может быть пустым"
            );
            athletica_core::ensure!(
                body.password == body.confirmation,
                "ADMIN_PASSWORD_MISMATCH",
                "Пароли не совпадают"
            );
            let hash = tokio::task::spawn_blocking(move || {
                domain::passwords::password_hash(&body.password)
            })
            .await
            .map_err(|error| AppError::Internal(error.into()))??;
            let updated =
                sqlx::query("UPDATE users SET password_hash = $1 WHERE id = $2 AND login = $3")
                    .bind(hash)
                    .bind(user_id)
                    .bind(login)
                    .execute(&mut **tx)
                    .await?
                    .rows_affected();
            athletica_core::ensure!(
                updated == 1,
                "ADMIN_USER_CHANGED",
                "Выбранная учётная запись изменилась"
            );
            audit::write(tx, attempt, &target, self.clock.now(), None, None, None).await
        })
        .await
    }

    /// Подписывает точный фильтр предпросмотра под именем текущего оператора.
    fn retry_mac(
        &self,
        operator: &str,
        filter: &AdminRetryInput,
    ) -> Result<Hmac<Sha256>, AppError> {
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.signing_key)
            .map_err(|error| AppError::Internal(error.into()))?;
        mac.update(b"platform-admin:retry-failed\0");
        mac.update(operator.as_bytes());
        mac.update(b"\0");
        mac.update(&serde_json::to_vec(filter).map_err(|error| AppError::Internal(error.into()))?);
        Ok(mac)
    }

    /// Считает неуспешные события в выбранной области.
    pub(super) async fn preview_failed(
        &self,
        operator: &str,
        filter: AdminRetryInput,
    ) -> Result<AdminRetryPreview, AppError> {
        retry_target(&filter)?;
        let mut conn = self.db.acquire().await?;
        let count =
            outbox::count_failed(&mut conn, filter.org_id, filter.event_id.map(|id| id.0)).await?;
        let confirmation = Base64UrlUnpadded::encode_string(
            &self.retry_mac(operator, &filter)?.finalize().into_bytes(),
        );
        Ok(AdminRetryPreview {
            scope: filter.scope,
            org_id: filter.org_id,
            event_id: filter.event_id,
            count,
            confirmation,
        })
    }

    /// Возвращает текущие неуспешные события в подтверждённой области.
    pub(super) async fn retry_failed(
        &self,
        attempt: &Attempt,
        body: AdminRetryConfirmation,
    ) -> Result<AdminRetryResult, AppError> {
        let filter = AdminRetryInput {
            scope: body.scope,
            org_id: body.org_id,
            event_id: body.event_id,
        };
        let target = retry_target(&filter)?;
        let _ = attempt.target.set(target.clone());
        let mac = self.retry_mac(&attempt.operator, &filter)?;
        athletica_core::ensure!(
            Base64UrlUnpadded::decode_vec(&body.confirmation)
                .is_ok_and(|bytes| mac.verify_slice(&bytes).is_ok()),
            "ADMIN_RETRY_CONFIRMATION_INVALID",
            "Повторите предпросмотр выбранной области"
        );
        transaction(&self.db, async |tx| {
            let count =
                outbox::retry_failed(tx, filter.org_id, filter.event_id.map(|id| id.0)).await?;
            let result = AdminRetryResult {
                scope: filter.scope,
                org_id: filter.org_id,
                event_id: filter.event_id,
                count: i64::try_from(count).map_err(|error| AppError::Internal(error.into()))?,
            };
            audit::write(
                tx,
                attempt,
                &target,
                self.clock.now(),
                None,
                Some(Detail::Retry(&result)),
                None,
            )
            .await?;
            Ok(result)
        })
        .await
    }
}

/// Проверяет соответствие фильтров явно выбранной области.
fn retry_target(filter: &AdminRetryInput) -> Result<Target, AppError> {
    let kind = match (filter.scope, filter.org_id, filter.event_id) {
        (AdminRetryScope::Event, _, Some(_)) => AdminTargetKind::Event,
        (AdminRetryScope::Organization, Some(_), None) => AdminTargetKind::Organization,
        (AdminRetryScope::Platform, None, None) => AdminTargetKind::Platform,
        _ => {
            return Err(AppError::domain(
                "ADMIN_RETRY_SCOPE_INVALID",
                "Укажите фильтры для выбранной области",
            ));
        }
    };
    Ok(Target::scope(kind, filter.org_id, filter.event_id))
}
