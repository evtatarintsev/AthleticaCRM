//! Актуальные предметные данные для одного шага процесса истечения абонемента.

use athletica_core::auth::Actor;
use athletica_core::errors::AppError;
use athletica_core::ids::MembershipId;
use i18n::clients::CLIENT_NOT_FOUND;
use jiff::civil::Date;
use sqlx::PgConnection;

use crate::auth::EMPLOYEE_ACTIVE_SQL;
use crate::memberships::{self, Membership};

/// Данные абонемента, его клиента и выдавшего сотрудника в организации процесса.
#[derive(Debug)]
pub struct MembershipContext<'a> {
    /// Организация и язык операции.
    pub(super) actor: Actor<'a>,
    /// Прочитанный абонемент.
    pub(super) membership: Membership,
    /// Текущая дата организации.
    pub(super) today: Date,
    /// Имя клиента абонемента.
    pub(super) client_name: String,
    /// Адрес из основного контакта типа email.
    pub(super) client_email: Option<String>,
    /// Выдавший сотрудник существует в организации.
    pub(super) issuer_present: bool,
    /// У выдавшего сотрудника есть действующий доступ.
    pub(super) issuer_available: bool,
}

impl<'a> MembershipContext<'a> {
    /// Читает данные для шага. Дата передаётся в часовом поясе организации.
    /// Абонемент блокируется до конца транзакции по правилам репозитория абонементов.
    pub async fn load(
        actor: Actor<'a>,
        tx: &mut PgConnection,
        membership_id: MembershipId,
        today: Date,
    ) -> Result<Self, AppError> {
        let membership = memberships::by_id(actor, tx, membership_id).await?;
        Self::with_membership(actor, tx, membership, today).await
    }

    /// Читает пример для предпросмотра без блокировки абонемента.
    pub(super) async fn snapshot(
        actor: Actor<'a>,
        conn: &mut PgConnection,
        membership_id: MembershipId,
        today: Date,
    ) -> Result<Self, AppError> {
        let membership = memberships::snapshot_by_id(actor, conn, membership_id).await?;
        Self::with_membership(actor, conn, membership, today).await
    }

    /// Дополняет снимок данными клиента и выдавшего сотрудника.
    async fn with_membership(
        actor: Actor<'a>,
        conn: &mut PgConnection,
        membership: Membership,
        today: Date,
    ) -> Result<Self, AppError> {
        let details: Option<(String, Option<String>, bool, bool)> = sqlx::query_as(&format!(
            "SELECT c.name, cc.value, e.id IS NOT NULL, {EMPLOYEE_ACTIVE_SQL}
             FROM clients c
             LEFT JOIN client_contacts cc
               ON cc.client_id = c.id AND cc.org_id = c.org_id AND cc.type = 'EMAIL' AND cc.is_primary
             LEFT JOIN employees e ON e.id = $3 AND e.org_id = c.org_id
             WHERE c.id = $1 AND c.org_id = $2"
        ))
        .bind(membership.terms().client_id)
        .bind(actor.org_id())
        .bind(membership.terms().issued_by)
        .fetch_optional(conn)
        .await?;
        let (client_name, client_email, issuer_present, issuer_available) = athletica_core::ensure_some!(
            details,
            "CLIENT_NOT_FOUND",
            CLIENT_NOT_FOUND.get(actor.lang())
        );
        Ok(Self {
            actor,
            membership,
            today,
            client_name,
            client_email,
            issuer_present,
            issuer_available,
        })
    }

    /// Абонемент, прочитанный для шага.
    pub fn membership(&self) -> &Membership {
        &self.membership
    }

    /// Даты срока, если абонемент был активирован.
    pub(super) fn term_dates(&self) -> (Option<Date>, Option<Date>) {
        match &self.membership {
            Membership::Inactive(_) => (None, None),
            Membership::Active(value) => (Some(value.start_date), Some(value.end_date)),
            Membership::Closed(value) => (Some(value.start_date), Some(value.end_date)),
            Membership::Revoked(value) => (value.start_date, value.end_date),
        }
    }
}
