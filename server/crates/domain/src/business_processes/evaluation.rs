//! Вычисление зарегистрированных условий над данными шага.

use athletica_core::enums::{FreezeStatus, TermPosition};
use athletica_core::errors::AppError;
use athletica_core::subscription::ActiveStatus;
use i18n::business_processes::COMPARISON_INCOMPATIBLE;

use crate::memberships::Membership;

use super::conditions::{
    Comparison, ComparisonField, ComparisonOperator, ComparisonValue, Condition, FreezeState,
    MembershipState,
};
use super::context::MembershipContext;
use super::validation::comparison_is_compatible;

/// Вычисляет условие шлюза и возвращает ошибку схемы при несовместимом сравнении.
pub fn evaluate(
    context: &MembershipContext<'_>,
    condition: &Condition<Comparison>,
) -> Result<bool, AppError> {
    match condition {
        Condition::Compare { comparison } => compare(context, *comparison),
        Condition::All { conditions } => conditions.iter().try_fold(true, |result, condition| {
            Ok(result & evaluate(context, condition)?)
        }),
        Condition::Any { conditions } => conditions.iter().try_fold(false, |result, condition| {
            Ok(result | evaluate(context, condition)?)
        }),
    }
}

/// Сравнивает значение поля с настроенным значением, сохраняя отсутствие числового остатка.
fn compare(context: &MembershipContext<'_>, comparison: Comparison) -> Result<bool, AppError> {
    use ComparisonField as Field;
    use ComparisonOperator as Operator;
    use ComparisonValue as Value;

    let incompatible = || {
        AppError::domain(
            "BUSINESS_PROCESS_CONDITION",
            COMPARISON_INCOMPATIBLE.get(context.actor.lang()),
        )
    };
    athletica_core::ensure!(comparison_is_compatible(comparison), incompatible());

    let remaining = context.membership.terms().sessions_remaining;
    let equal = match (comparison.field, comparison.value) {
        (Field::MembershipState, Value::MembershipState(expected)) => {
            let actual = match context.membership {
                Membership::Inactive(_) => MembershipState::Inactive,
                Membership::Active(_) => MembershipState::Active,
                Membership::Closed(_) => MembershipState::Closed,
                Membership::Revoked(_) => MembershipState::Revoked,
            };
            actual == expected
        }
        (Field::TermPosition, Value::TermPosition(expected)) => {
            let (start, end) = context.term_dates();
            let actual = start
                .zip(end)
                .map_or(TermPosition::NotStarted, |(start, end)| {
                    ActiveStatus::of(start, end, remaining, context.today).term_position
                });
            actual == expected
        }
        (Field::RemainingSessions, Value::Number(expected)) => {
            // У безлимита нет числового остатка, поэтому любое числовое сравнение ложно.
            return Ok(remaining.is_some_and(|actual| {
                let actual = i64::from(actual);
                let expected = i64::from(expected);
                match comparison.operator {
                    Operator::Eq => actual == expected,
                    Operator::Ne => actual != expected,
                    Operator::Lt => actual < expected,
                    Operator::Le => actual <= expected,
                    Operator::Gt => actual > expected,
                    Operator::Ge => actual >= expected,
                }
            }));
        }
        (Field::FreezeState, Value::FreezeState(expected)) => {
            let freeze = match &context.membership {
                Membership::Active(active) => active.freeze.as_ref(),
                _ => None,
            };
            let actual = match freeze {
                None => FreezeState::None,
                Some(freeze) => match freeze.status_at(context.today) {
                    Some(FreezeStatus::Scheduled) => FreezeState::Scheduled,
                    Some(FreezeStatus::Active) => FreezeState::Active,
                    None => FreezeState::Expired,
                },
            };
            actual == expected
        }
        (Field::Unlimited, Value::Boolean(expected)) => remaining.is_none() == expected,
        (Field::IssuerPresent, Value::Boolean(expected)) => context.issuer_present == expected,
        (Field::IssuerAvailable, Value::Boolean(expected)) => context.issuer_available == expected,
        (Field::ClientEmailPresent, Value::Boolean(expected)) => {
            context
                .client_email
                .as_deref()
                .is_some_and(|email| !email.trim().is_empty())
                == expected
        }
        _ => return Err(incompatible()),
    };
    Ok(if comparison.operator == Operator::Eq {
        equal
    } else {
        !equal
    })
}
