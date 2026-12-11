use athletica_core::auth::SystemCtx;
use i18n::memberships::MEMBERSHIP_EXTENSION_DATE_OUT_OF_RANGE;
use jiff::Span;

use super::{
    ActiveMembership, Actor, AppError, BusinessProcessStepId, CloseReason, ClosedMembership, Date,
    Membership, PgConnection, PositiveInt, error,
};

impl Membership {
    /// Закрывает заблокированный через [super::by_id] абонемент от имени системы.
    /// Вызывающий фиксирует предметный эффект вместе с результатом шага.
    pub async fn close_by_business_process(
        self,
        ctx: &SystemCtx,
        tx: &mut PgConnection,
        step_id: BusinessProcessStepId,
        today: Date,
    ) -> Result<ClosedMembership, AppError> {
        let actor = Actor::System(ctx);
        self.active_for_transition(actor)?
            .close_with_step(
                actor,
                tx,
                CloseReason::BusinessProcess,
                today,
                Some(step_id),
            )
            .await
    }

    /// Прибавляет [days] к текущему окончанию абонемента, заблокированного через [super::by_id].
    /// Причина уже подставлена из шаблона, результат шага фиксирует вызывающий.
    pub async fn extend_by_business_process(
        self,
        ctx: &SystemCtx,
        tx: &mut PgConnection,
        step_id: BusinessProcessStepId,
        days: PositiveInt,
        reason: &str,
        today: Date,
    ) -> Result<ActiveMembership, AppError> {
        let actor = Actor::System(ctx);
        let active = self.active_for_transition(actor)?;
        let end = end_after_extension(&active, actor, days)?;
        active
            .extend(actor, tx, end, reason, today, Some(step_id))
            .await
    }

    /// Вычисляет состояние после закрытия блоком бизнес-процесса.
    pub(crate) fn preview_business_process_close(
        self,
        actor: Actor<'_>,
        today: Date,
    ) -> Result<ClosedMembership, AppError> {
        Ok(self
            .active_for_transition(actor)?
            .closed(CloseReason::BusinessProcess, today))
    }

    /// Проверяет продление и вычисляет новое состояние и нормализованную причину.
    pub(crate) fn preview_business_process_extension<'a>(
        self,
        actor: Actor<'_>,
        days: PositiveInt,
        reason: &'a str,
        today: Date,
    ) -> Result<(ActiveMembership, &'a str), AppError> {
        let active = self.active_for_transition(actor)?;
        let end = end_after_extension(&active, actor, days)?;
        let reason = active.validate_extension(actor, end, reason, today)?;
        Ok((active.extended_to(end, today), reason))
    }
}

/// Прибавляет [days] к текущему окончанию абонемента.
fn end_after_extension(
    active: &ActiveMembership,
    actor: Actor<'_>,
    days: PositiveInt,
) -> Result<Date, AppError> {
    Span::new()
        .try_days(days.get())
        .and_then(|span| active.end_date.checked_add(span))
        .map_err(|_| {
            error(
                actor,
                "EXTENSION_DATE_OUT_OF_RANGE",
                MEMBERSHIP_EXTENSION_DATE_OUT_OF_RANGE,
            )
        })
}
