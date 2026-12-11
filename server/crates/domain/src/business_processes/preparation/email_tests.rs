use std::time::Duration;

use athletica_core::auth::Actor;
use athletica_core::enums::ContactType;
use athletica_core::ids::{OrgEmailId, OrgId};
use jiff::civil::date;

use crate::mail::{Email, outbox};
use crate::testing::{Issue, MembershipFixture, MessagingFixture};

use super::{EmailRecipient, MembershipContext, TextField, TextFragment, enqueue_email};

#[tokio::test]
async fn email_step_enqueues_one_immutable_letter_for_its_organization() -> anyhow::Result<()> {
    let fixture = MembershipFixture::new().await?;
    let org_id = fixture.system.org_id;
    let contacts = MessagingFixture::new(&fixture.db.pool);
    let client = contacts.client(org_id, "Анна <b>&</b>").await;
    let primary = contacts
        .contact(org_id, client, ContactType::Email, "primary@example.org")
        .await;
    contacts
        .contact(org_id, client, ContactType::Email, "secondary@example.org")
        .await;
    let membership = fixture.issue(client, Issue::default()).await?.terms().id;
    let mut tx = fixture.db.pool.begin().await?;
    let context = MembershipContext::load(
        Actor::System(&fixture.system),
        &mut tx,
        membership,
        date(2026, 11, 20),
    )
    .await?;
    let name = TextFragment::Field {
        field: TextField::ClientName,
    };
    let id = enqueue_email(
        &context,
        &mut tx,
        EmailRecipient::ClientPrimaryEmail,
        &[
            TextFragment::Text {
                text: "Абонемент: ".into(),
            },
            name.clone(),
        ],
        &[
            TextFragment::Text {
                text: "Здравствуйте!\n".into(),
            },
            name,
        ],
    )
    .await?;
    tx.commit().await?;

    let mut conn = fixture.db.pool.acquire().await?;
    let rows: Vec<(OrgEmailId, OrgId)> = sqlx::query_as("SELECT id, org_id FROM org_emails")
        .fetch_all(&mut *conn)
        .await?;
    assert_eq!(rows, [(id, org_id)]);
    let expected = Email {
        to: vec!["primary@example.org".into()],
        subject: "Абонемент: Анна <b>&</b>".into(),
        text: "Здравствуйте!\nАнна <b>&</b>".into(),
        html: "<div style=\"white-space: pre-wrap\">Здравствуйте!\nАнна &lt;b&gt;&amp;&lt;/b&gt;</div>"
            .into(),
    };
    let lease = Duration::from_secs(60);
    let first = outbox::claim_pending(&mut conn, 1, lease).await?.remove(0);
    assert_eq!(first.id, id);
    assert_eq!(first.email, expected);

    sqlx::query("UPDATE clients SET name = 'Новое имя' WHERE id = $1")
        .bind(client)
        .execute(&mut *conn)
        .await?;
    sqlx::query("UPDATE client_contacts SET value = 'new@example.org' WHERE id = $1")
        .bind(primary)
        .execute(&mut *conn)
        .await?;

    outbox::retry_later(&mut conn, &first, Duration::ZERO).await?;
    let retried = outbox::claim_pending(&mut conn, 2, lease).await?;
    assert_eq!(retried.len(), 1);
    assert_eq!(retried[0].id, id);
    assert_eq!(retried[0].email, expected);
    Ok(())
}

#[tokio::test]
async fn email_step_leaves_queue_empty_when_preparation_fails() -> anyhow::Result<()> {
    let fixture = MembershipFixture::new().await?;
    let org_id = fixture.system.org_id;
    let contacts = MessagingFixture::new(&fixture.db.pool);
    let client = contacts.client(org_id, "Анна").await;
    let primary = contacts
        .contact(org_id, client, ContactType::Email, "primary@example.org")
        .await;
    let membership = fixture.issue(client, Issue::default()).await?.terms().id;
    let mut tx = fixture.db.pool.begin().await?;
    let actor = Actor::System(&fixture.system);
    let today = date(2026, 11, 20);
    let context = MembershipContext::load(actor, &mut tx, membership, today).await?;
    let error = enqueue_email(
        &context,
        &mut tx,
        EmailRecipient::ClientPrimaryEmail,
        &[TextFragment::Text {
            text: "Абонемент\r\nBcc: other@example.org".into(),
        }],
        &[],
    )
    .await
    .unwrap_err();
    assert_eq!(error.code(), "BUSINESS_PROCESS_EMAIL_SUBJECT");

    sqlx::query("DELETE FROM client_contacts WHERE id = $1")
        .bind(primary)
        .execute(&mut *tx)
        .await?;
    let context = MembershipContext::load(actor, &mut tx, membership, today).await?;
    let error = enqueue_email(
        &context,
        &mut tx,
        EmailRecipient::ClientPrimaryEmail,
        &[TextFragment::Text {
            text: "Абонемент".into(),
        }],
        &[],
    )
    .await
    .unwrap_err();
    assert_eq!(error.code(), "BUSINESS_PROCESS_EMAIL_ADDRESS");
    tx.commit().await?;

    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM org_emails")
        .fetch_one(&fixture.db.pool)
        .await?;
    assert_eq!(count, 0);
    Ok(())
}
