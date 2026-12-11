//! Проверки контекста, вычисления шлюза и подготовки блока.

use athletica_core::auth::Actor;
use athletica_core::enums::{ContactType, TermPosition};
use athletica_core::ids::EmployeeId;
use jiff::civil::date;
use sqlx::PgConnection;

use crate::testing::{Issue, MembershipFixture, MessagingFixture};

use super::conditions::{
    Comparison, ComparisonField as Field, ComparisonOperator as Op, ComparisonValue as Value,
    Condition, FreezeState, MembershipState,
};
use super::context::MembershipContext;
use super::evaluation::evaluate;
use super::nodes::{EmailRecipient, NotificationRecipient, TaskAssignee, TextField, TextFragment};
use super::preparation::{
    enqueue_email, prepare_email, resolve_notification_recipient, resolve_task_assignee,
};

fn condition(field: Field, operator: Op, value: Value) -> Condition<Comparison> {
    Condition::Compare {
        comparison: Comparison {
            field,
            operator,
            value,
        },
    }
}

fn literal(text: &str) -> TextFragment {
    TextFragment::Text { text: text.into() }
}

#[tokio::test]
async fn null_remaining_differs_from_zero_and_invalid_comparisons_fail() -> anyhow::Result<()> {
    let fixture = MembershipFixture::new().await?;
    let actor = Actor::System(&fixture.system);
    let client = fixture.client().await?;
    let unlimited = fixture
        .issue(
            client,
            Issue {
                sessions: None,
                ..Issue::default()
            },
        )
        .await?;
    let limited = fixture.issue(client, Issue::default()).await?;
    fixture.set_remaining(limited.terms().id, 0).await?;
    let mut conn = fixture.db.pool.acquire().await?;
    let today = date(2026, 11, 20);
    let unlimited = MembershipContext::load(actor, &mut conn, unlimited.terms().id, today).await?;
    let limited = MembershipContext::load(actor, &mut conn, limited.terms().id, today).await?;

    for &op in super::validation::comparison_operators(Field::RemainingSessions) {
        assert!(!evaluate(
            &unlimited,
            &condition(Field::RemainingSessions, op, Value::Number(0))
        )?);
    }
    let zero = condition(Field::RemainingSessions, Op::Eq, Value::Number(0));
    let is_unlimited = condition(Field::Unlimited, Op::Eq, Value::Boolean(true));
    assert!(evaluate(&limited, &zero)?);
    assert!(evaluate(&unlimited, &is_unlimited)?);
    assert!(!evaluate(&limited, &is_unlimited)?);

    let registered_values = Condition::All {
        conditions: vec![
            condition(
                Field::MembershipState,
                Op::Eq,
                Value::MembershipState(MembershipState::Active),
            ),
            condition(
                Field::TermPosition,
                Op::Eq,
                Value::TermPosition(TermPosition::Expired),
            ),
            condition(
                Field::FreezeState,
                Op::Eq,
                Value::FreezeState(FreezeState::None),
            ),
            condition(Field::IssuerPresent, Op::Eq, Value::Boolean(true)),
            condition(Field::IssuerAvailable, Op::Eq, Value::Boolean(true)),
            condition(Field::ClientEmailPresent, Op::Eq, Value::Boolean(false)),
        ],
    };
    assert!(evaluate(&limited, &registered_values)?);
    assert!(evaluate(
        &limited,
        &Condition::Any {
            conditions: vec![is_unlimited, zero.clone()]
        }
    )?);

    for invalid in [
        condition(Field::RemainingSessions, Op::Eq, Value::Boolean(false)),
        condition(Field::IssuerAvailable, Op::Gt, Value::Boolean(true)),
    ] {
        let nested = Condition::Any {
            conditions: vec![zero.clone(), invalid],
        };
        assert_eq!(
            evaluate(&limited, &nested).unwrap_err().code(),
            "BUSINESS_PROCESS_CONDITION"
        );
    }
    Ok(())
}

#[tokio::test]
async fn email_uses_primary_contact_escapes_html_and_rejects_header_injection() -> anyhow::Result<()>
{
    let fixture = MembershipFixture::new().await?;
    let actor = Actor::System(&fixture.system);
    let contacts = MessagingFixture::new(&fixture.db.pool);
    let name = "<img src=x onerror=alert(1)> & \"Иван\"";
    let client = contacts.client(fixture.system.org_id, name).await;
    let primary = contacts
        .contact(
            fixture.system.org_id,
            client,
            ContactType::Email,
            "primary@example.org",
        )
        .await;
    contacts
        .contact(
            fixture.system.org_id,
            client,
            ContactType::Email,
            "secondary@example.org",
        )
        .await;
    let membership = fixture.issue(client, Issue::default()).await?.terms().id;
    let mut conn = fixture.db.pool.acquire().await?;
    let today = date(2026, 11, 20);
    let context = MembershipContext::load(actor, &mut conn, membership, today).await?;
    let client_name = TextFragment::Field {
        field: TextField::ClientName,
    };
    let subject = [literal("Абонемент")];
    let email = prepare_email(
        &context,
        &mut conn,
        EmailRecipient::ClientPrimaryEmail,
        &subject,
        &[literal("<b>Привет</b>\n"), client_name.clone()],
    )
    .await?;
    assert_eq!(email.to, ["primary@example.org"]);
    assert_eq!(email.subject, "Абонемент");
    assert_eq!(email.text, format!("<b>Привет</b>\n{name}"));
    assert!(email.html.contains(
        "&lt;b&gt;Привет&lt;/b&gt;\n&lt;img src=x onerror=alert(1)&gt; &amp; &quot;Иван&quot;"
    ));
    assert!(!email.html.contains("<img"));

    let error = prepare_email(
        &context,
        &mut conn,
        EmailRecipient::ClientPrimaryEmail,
        &[literal("Тема\r\nBcc: other@example.org")],
        &[],
    )
    .await
    .unwrap_err();
    assert_eq!(error.code(), "BUSINESS_PROCESS_EMAIL_SUBJECT");

    sqlx::query("UPDATE clients SET name = $1 WHERE id = $2")
        .bind("Иван\r\nBcc: other@example.org")
        .bind(client)
        .execute(&mut *conn)
        .await?;
    let context = MembershipContext::load(actor, &mut conn, membership, today).await?;
    let error = prepare_email(
        &context,
        &mut conn,
        EmailRecipient::ClientPrimaryEmail,
        &[client_name],
        &[],
    )
    .await
    .unwrap_err();
    assert_eq!(error.code(), "BUSINESS_PROCESS_EMAIL_SUBJECT");

    sqlx::query("UPDATE client_contacts SET value = $1 WHERE id = $2")
        .bind("primary@example.org\r\nBcc: other@example.org")
        .bind(primary)
        .execute(&mut *conn)
        .await?;
    let context = MembershipContext::load(actor, &mut conn, membership, today).await?;
    let error = prepare_email(
        &context,
        &mut conn,
        EmailRecipient::ClientPrimaryEmail,
        &subject,
        &[],
    )
    .await
    .unwrap_err();
    assert_eq!(error.code(), "BUSINESS_PROCESS_EMAIL_ADDRESS");

    sqlx::query("UPDATE client_contacts SET value = 'buyer@example.org-' WHERE id = $1")
        .bind(primary)
        .execute(&mut *conn)
        .await?;
    let context = MembershipContext::load(actor, &mut conn, membership, today).await?;
    let result = enqueue_email(
        &context,
        &mut conn,
        EmailRecipient::ClientPrimaryEmail,
        &subject,
        &[],
    )
    .await;
    let queued: i64 = sqlx::query_scalar("SELECT count(*) FROM org_emails WHERE org_id = $1")
        .bind(fixture.system.org_id)
        .fetch_one(&mut *conn)
        .await?;
    assert_eq!(queued, 0, "результат постановки в очередь: {result:?}");
    assert_eq!(result.unwrap_err().code(), "BUSINESS_PROCESS_EMAIL_ADDRESS");
    Ok(())
}

#[tokio::test]
async fn recipients_are_resolved_against_current_organization_and_access() -> anyhow::Result<()> {
    let fixture = MembershipFixture::new().await?;
    let actor = Actor::System(&fixture.system);
    let client = fixture.client().await?;
    let membership = fixture.issue(client, Issue::default()).await?.terms().id;
    let (other, _) = fixture.other_org().await?;
    let issuer = fixture.ctx.employee.id;
    let mut conn = fixture.db.pool.acquire().await?;
    let today = date(2026, 11, 20);
    let context = MembershipContext::load(actor, &mut conn, membership, today).await?;
    let foreign_actor = Actor::Employee(&other);
    assert_eq!(
        MembershipContext::load(foreign_actor, &mut conn, membership, today)
            .await
            .unwrap_err()
            .code(),
        "MEMBERSHIP_NOT_FOUND"
    );
    assert_eq!(
        resolve_task_assignee(&context, &mut conn, TaskAssignee::Unassigned).await?,
        None
    );
    assert_eq!(
        resolve_task_assignee(&context, &mut conn, TaskAssignee::Issuer).await?,
        Some(issuer)
    );
    assert_eq!(
        resolve_notification_recipient(&context, &mut conn, NotificationRecipient::Issuer).await?,
        issuer
    );

    for employee_id in [EmployeeId::generate(), other.employee.id] {
        assert_eq!(
            resolve_notification_recipient(
                &context,
                &mut conn,
                NotificationRecipient::Employee { employee_id }
            )
            .await
            .unwrap_err()
            .code(),
            "BUSINESS_PROCESS_RECIPIENT_UNAVAILABLE"
        );
    }
    for recipient in [EmailRecipient::ClientPrimaryEmail, EmailRecipient::Issuer] {
        assert_eq!(
            prepare_email(&context, &mut conn, recipient, &[literal("Тема")], &[])
                .await
                .unwrap_err()
                .code(),
            "BUSINESS_PROCESS_EMAIL_ADDRESS"
        );
    }
    sqlx::query("UPDATE users SET login = 'owner@example.org' WHERE id = $1")
        .bind(fixture.ctx.user_id)
        .execute(&mut *conn)
        .await?;
    let subject = [literal("Тема")];
    let owner = EmailRecipient::Employee {
        employee_id: issuer,
    };
    for recipient in [owner, EmailRecipient::Issuer] {
        assert_eq!(
            prepare_email(&context, &mut conn, recipient, &subject, &[])
                .await?
                .to,
            ["owner@example.org"]
        );
    }

    sqlx::query("UPDATE employees SET blocked_at = '2026-11-20T12:00:00Z' WHERE id = $1")
        .bind(issuer)
        .execute(&mut *conn)
        .await?;
    for recipient in [
        owner,
        EmailRecipient::Employee {
            employee_id: other.employee.id,
        },
    ] {
        assert_eq!(
            prepare_email(&context, &mut conn, recipient, &subject, &[])
                .await
                .unwrap_err()
                .code(),
            "BUSINESS_PROCESS_RECIPIENT_UNAVAILABLE"
        );
    }
    assert_unavailable_issuer(&context, &mut conn).await;
    let context = MembershipContext::load(actor, &mut conn, membership, today).await?;
    assert!(evaluate(
        &context,
        &condition(Field::IssuerPresent, Op::Eq, Value::Boolean(true))
    )?);
    assert!(evaluate(
        &context,
        &condition(Field::IssuerAvailable, Op::Eq, Value::Boolean(false))
    )?);

    sqlx::query("UPDATE memberships SET issued_by = $1 WHERE id = $2")
        .bind(other.employee.id)
        .bind(membership)
        .execute(&mut *conn)
        .await?;
    let context = MembershipContext::load(actor, &mut conn, membership, today).await?;
    assert!(evaluate(
        &context,
        &condition(Field::IssuerPresent, Op::Eq, Value::Boolean(false))
    )?);
    assert_unavailable_issuer(&context, &mut conn).await;

    sqlx::query("UPDATE memberships SET issued_by = NULL WHERE id = $1")
        .bind(membership)
        .execute(&mut *conn)
        .await?;
    let context = MembershipContext::load(actor, &mut conn, membership, today).await?;
    assert_unavailable_issuer(&context, &mut conn).await;
    Ok(())
}

async fn assert_unavailable_issuer(context: &MembershipContext<'_>, conn: &mut PgConnection) {
    assert_eq!(
        resolve_task_assignee(context, conn, TaskAssignee::Issuer)
            .await
            .unwrap_err()
            .code(),
        "BUSINESS_PROCESS_RECIPIENT_UNAVAILABLE"
    );
    assert_eq!(
        prepare_email(
            context,
            conn,
            EmailRecipient::Issuer,
            &[literal("Тема")],
            &[]
        )
        .await
        .unwrap_err()
        .code(),
        "BUSINESS_PROCESS_RECIPIENT_UNAVAILABLE"
    );
}
