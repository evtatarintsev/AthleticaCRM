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

/// Значение и результат сравнения в контексте шага прогноза.
#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub struct EvaluatedComparison {
    /// Путь от корня блока до сравнения.
    pub path: String,
    /// Фактическое значение или отсутствие числового остатка у безлимита.
    pub actual: Option<ComparisonValue>,
    /// Результат сравнения.
    pub matched: bool,
}

/// Вычисляет условие шлюза при исполнении.
pub fn evaluate(
    context: &MembershipContext<'_>,
    condition: &Condition<Comparison>,
) -> Result<bool, AppError> {
    evaluate_at(context, condition, None, &mut Vec::new())
}

/// Вычисляет условие и собирает пояснение на том же снимке.
pub(super) fn explain(
    context: &MembershipContext<'_>,
    condition: &Condition<Comparison>,
) -> Result<(bool, Vec<EvaluatedComparison>), AppError> {
    let mut comparisons = Vec::new();
    let matched = evaluate_at(context, condition, Some("condition"), &mut comparisons)?;
    Ok((matched, comparisons))
}

/// Обходит все сравнения, сохраняя адреса при подготовке пояснения.
fn evaluate_at(
    context: &MembershipContext<'_>,
    condition: &Condition<Comparison>,
    path: Option<&str>,
    comparisons: &mut Vec<EvaluatedComparison>,
) -> Result<bool, AppError> {
    match condition {
        Condition::Compare { comparison } => {
            let (matched, actual) = compare(context, *comparison)?;
            if let Some(path) = path {
                comparisons.push(EvaluatedComparison {
                    path: format!("{path}.comparison"),
                    actual,
                    matched,
                });
            }
            Ok(matched)
        }
        Condition::All { conditions } | Condition::Any { conditions } => {
            let all = matches!(condition, Condition::All { .. });
            let mut matched = all;
            for (index, child) in conditions.iter().enumerate() {
                let child_path = path.map(|path| format!("{path}.conditions[{index}]"));
                let result = evaluate_at(context, child, child_path.as_deref(), comparisons)?;
                matched = if all {
                    matched & result
                } else {
                    matched | result
                };
            }
            Ok(matched)
        }
    }
}

/// Сравнивает значение поля с настроенным значением, сохраняя отсутствие числового остатка.
fn compare(
    context: &MembershipContext<'_>,
    comparison: Comparison,
) -> Result<(bool, Option<ComparisonValue>), AppError> {
    use ComparisonField as Field;
    use ComparisonOperator as Operator;
    use ComparisonValue as Value;

    athletica_core::ensure!(
        comparison_is_compatible(comparison),
        "BUSINESS_PROCESS_CONDITION",
        COMPARISON_INCOMPATIBLE.get(context.actor.lang())
    );

    let remaining = context.membership.terms().sessions_remaining;
    let actual = match comparison.field {
        Field::MembershipState => Value::MembershipState(match context.membership {
            Membership::Inactive(_) => MembershipState::Inactive,
            Membership::Active(_) => MembershipState::Active,
            Membership::Closed(_) => MembershipState::Closed,
            Membership::Revoked(_) => MembershipState::Revoked,
        }),
        Field::TermPosition => {
            let (start, end) = context.term_dates();
            Value::TermPosition(
                start
                    .zip(end)
                    .map_or(TermPosition::NotStarted, |(start, end)| {
                        ActiveStatus::of(start, end, remaining, context.today).term_position
                    }),
            )
        }
        Field::RemainingSessions => {
            let (Some(actual), Value::Number(expected)) = (remaining, comparison.value) else {
                return Ok((false, None));
            };
            let actual = u32::try_from(actual).map_err(|error| AppError::Internal(error.into()))?;
            let matched = match comparison.operator {
                Operator::Eq => actual == expected,
                Operator::Ne => actual != expected,
                Operator::Lt => actual < expected,
                Operator::Le => actual <= expected,
                Operator::Gt => actual > expected,
                Operator::Ge => actual >= expected,
            };
            return Ok((matched, Some(Value::Number(actual))));
        }
        Field::FreezeState => {
            let freeze = match &context.membership {
                Membership::Active(active) => active.freeze.as_ref(),
                _ => None,
            };
            Value::FreezeState(
                match freeze.and_then(|freeze| freeze.status_at(context.today)) {
                    None if freeze.is_none() => FreezeState::None,
                    None => FreezeState::Expired,
                    Some(FreezeStatus::Scheduled) => FreezeState::Scheduled,
                    Some(FreezeStatus::Active) => FreezeState::Active,
                },
            )
        }
        Field::Unlimited => Value::Boolean(remaining.is_none()),
        Field::IssuerPresent => Value::Boolean(context.issuer_present),
        Field::IssuerAvailable => Value::Boolean(context.issuer_available),
        Field::ClientEmailPresent => Value::Boolean(
            context
                .client_email
                .as_deref()
                .is_some_and(|email| !email.trim().is_empty()),
        ),
    };
    let equal = actual == comparison.value;
    Ok((
        if comparison.operator == Operator::Eq {
            equal
        } else {
            !equal
        },
        Some(actual),
    ))
}
