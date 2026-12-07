//! Проекции управления кабинетом из CRM — аналог `read/clientappadmin`.

use api::generated::models::ClientAppInvitePreviewResponse;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::ids::GroupId;
use sqlx::PgConnection;

/// Подготовка массового приглашения среди активных клиентов организации [ctx] ([group_ids] `None`) или участников
/// групп [group_ids]: сколько готовы (есть номер, который ещё не приглашали) и сколько без телефона.
pub async fn invite_preview(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    group_ids: Option<&[GroupId]>,
) -> Result<ClientAppInvitePreviewResponse, AppError> {
    let (ready, without_phone): (i64, i64) = sqlx::query_as(
        "WITH phones AS (
             SELECT c.id AS client_id, normalized_phone(cc.value) AS digits
             FROM clients c
             LEFT JOIN client_contacts cc
                 ON cc.client_id = c.id AND cc.org_id = c.org_id AND cc.type = 'PHONE' AND normalized_phone(cc.value) <> ''
             WHERE c.org_id = $1 AND c.state = 'ACTIVE'
               AND ($2 OR EXISTS (
                   SELECT 1 FROM enrollments e
                   WHERE e.client_id = c.id AND e.left_at IS NULL AND e.group_id = ANY($3)
               ))
         )
         SELECT
             count(DISTINCT p.client_id) FILTER (
                 WHERE p.digits IS NOT NULL AND NOT EXISTS (
                     SELECT 1 FROM client_app_access a
                     WHERE a.org_id = $1 AND a.client_id = p.client_id AND a.phone_digits = p.digits
                 )
             ) AS ready,
             count(DISTINCT p.client_id) FILTER (
                 WHERE NOT EXISTS (SELECT 1 FROM phones q WHERE q.client_id = p.client_id AND q.digits IS NOT NULL)
             ) AS without_phone
         FROM phones p",
    )
    .bind(ctx.org_id)
    .bind(group_ids.is_none())
    .bind(group_ids.unwrap_or_default())
    .fetch_one(conn)
    .await?;
    Ok(ClientAppInvitePreviewResponse {
        ready: i32::try_from(ready).unwrap_or(i32::MAX),
        without_phone: i32::try_from(without_phone).unwrap_or(i32::MAX),
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "тесты")]

    use athletica_core::ids::ClientId;
    use athletica_core::testing::clientapp::{ClientAppFixture, MOM};
    use jiff::civil::date;

    use super::*;

    #[tokio::test]
    async fn preview_counts_ready_and_without_phone_in_own_org_and_groups() {
        let fixture = ClientAppFixture::new().await;
        let dynamo = fixture.org("Динамо", true).await;
        let ctx = fixture.owner(dynamo).await;
        let ready = fixture.client(dynamo, MOM, None, "Иван").await;
        fixture
            .client(dynamo, "+7 999 000-00-01", Some("INVITED"), "Мария")
            .await;
        let partly = fixture
            .client(dynamo, "+7 999 000-00-02", Some("NOT_ME"), "Олег")
            .await;
        fixture.phone(dynamo, partly, "+7 999 000-00-03").await;
        let silent = ClientId::generate();
        sqlx::query(
            "INSERT INTO clients (id, org_id, name, gender) VALUES ($1, $2, 'Без телефона', 'MALE')",
        )
        .bind(silent)
        .bind(dynamo)
        .execute(&fixture.db.pool)
        .await
        .unwrap();
        let archived = fixture
            .client(dynamo, "+7 999 000-00-04", None, "Архив")
            .await;
        sqlx::query("UPDATE clients SET state = 'ARCHIVED' WHERE id = $1")
            .bind(archived)
            .execute(&fixture.db.pool)
            .await
            .unwrap();
        let volna = fixture.org("Волна", true).await;
        fixture.client(volna, MOM, None, "Чужой").await;
        let group = fixture.group(dynamo, "Дети").await;
        fixture.enroll(group, ready, date(2030, 1, 1), None).await;
        fixture.enroll(group, silent, date(2030, 1, 1), None).await;
        let mut conn = fixture.db.pool.acquire().await.unwrap();

        let all = invite_preview(&ctx, &mut conn, None).await.unwrap();
        let in_group = invite_preview(&ctx, &mut conn, Some(&[group]))
            .await
            .unwrap();

        assert_eq!((all.ready, all.without_phone), (2, 1));
        assert_eq!((in_group.ready, in_group.without_phone), (1, 1));
    }
}
