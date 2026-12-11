//! Регрессии повторного истечения абонемента после изменения срока.

use athletica_core::ids::BusinessProcessVersionId;
use domain::business_processes::runs;

use super::*;

/// Публикует шаблон для проверки смены привязки между двумя эпизодами.
async fn publish(
    env: &Env,
    template: templates::Template,
    binding_revision: i64,
) -> BusinessProcessVersionId {
    let ctx = &env.f.ctx;
    let mut tx = env.f.db.pool.begin().await.unwrap();
    let draft = templates::install_template(ctx.into(), &mut tx, template, ctx.lang)
        .await
        .unwrap();
    let publication = publication::publish(
        ctx,
        &mut tx,
        draft.id,
        draft.revision,
        binding_revision,
        env.clock.now(),
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    publication.version_id
}

/// Продлевает до текущей даты организации и проверяет состояние внутри транзакции.
async fn extend_to_today(env: &Env, id: MembershipId, commit: bool) {
    let actor = Actor::Employee(&env.f.ctx);
    let mut tx = env.f.db.pool.begin().await.unwrap();
    let today = org::today_of(actor, &mut tx, env.clock.now())
        .await
        .unwrap();
    assert_eq!(today, date(2026, 11, 23));
    let extended = memberships::by_id(actor, &mut tx, id)
        .await
        .unwrap()
        .extend_manually(actor, &mut tx, today, "продление", today)
        .await
        .unwrap();
    assert_eq!(extended.end_date, today);
    let state: (jiff_sqlx::Date, Option<jiff_sqlx::Timestamp>) =
        sqlx::query_as("SELECT end_date, expiration_reported_at FROM memberships WHERE id = $1")
            .bind(id)
            .fetch_one(&mut *tx)
            .await
            .unwrap();
    assert_eq!(state, (today.to_sqlx(), None));
    if commit {
        tx.commit().await.unwrap();
    } else {
        tx.rollback().await.unwrap();
    }
}

/// Системное и ручное продление меняют эпизод по местной дате, сохраняя закреплённый запуск.
#[tokio::test]
async fn extension_reopens_expiration_episode_and_keeps_pinned_run() {
    let env = Env::new().await;
    sqlx::query("UPDATE organizations SET timezone = 'Asia/Yekaterinburg' WHERE id = $1")
        .bind(env.f.ctx.org_id)
        .execute(&env.f.db.pool)
        .await
        .unwrap();
    let first = publish(&env, templates::Template::ExtendAndNotify, 0).await;
    let id = env.issue(env.f.client().await.unwrap(), |_| {}).await;
    let other = env
        .issue(env.f.client().await.unwrap(), |it| it.issued_on = oct(17))
        .await;

    env.clock.set("2026-11-22T19:00:00Z".parse().unwrap());
    env.pass().await;
    let reported = Some(env.clock.now().to_sqlx());
    assert_eq!(env.expiration(id).await, (reported, 1, 1));
    let second = publish(&env, templates::Template::CloseExpired, 1).await;
    for _ in 0..12 {
        if !runs::run_one(&env.f.db.pool, env.clock.now())
            .await
            .unwrap()
        {
            break;
        }
    }
    let (version, state): (BusinessProcessVersionId, String) = sqlx::query_as(
        "SELECT r.version_id, r.state FROM business_process_runs r
         JOIN domain_events e ON (e.org_id, e.id) = (r.org_id, r.source_event_id)
         WHERE e.payload->>'membershipId' = $1",
    )
    .bind(id.to_string())
    .fetch_one(&env.f.db.pool)
    .await
    .unwrap();
    assert_eq!((version, state.as_str()), (first, "SUCCEEDED"));
    assert_eq!(
        active(env.f.reload(id).await.unwrap()).end_date,
        date(2026, 11, 22)
    );
    assert_eq!(
        active(env.f.reload(other).await.unwrap()).end_date,
        date(2026, 11, 23)
    );
    assert_eq!(env.expiration(other).await, (None, 1, 0));
    env.pass().await;
    assert_eq!(env.expiration(id).await, (reported, 1, 0));

    extend_to_today(&env, id, false).await;
    assert_eq!(
        active(env.f.reload(id).await.unwrap()).end_date,
        date(2026, 11, 22)
    );
    assert_eq!(env.expiration(id).await, (reported, 1, 0));
    extend_to_today(&env, id, true).await;
    assert_eq!(
        active(env.f.reload(id).await.unwrap()).end_date,
        date(2026, 11, 23)
    );
    env.pass().await;
    assert_eq!(env.expiration(id).await, (None, 1, 0));

    env.clock.set("2026-11-23T19:00:00Z".parse().unwrap());
    env.pass().await;
    env.pass().await;
    assert_eq!(
        env.expiration(id).await,
        (Some(env.clock.now().to_sqlx()), 2, 1)
    );
    let version: BusinessProcessVersionId = sqlx::query_scalar(
        "SELECT r.version_id FROM business_process_runs r
         JOIN domain_events e ON (e.org_id, e.id) = (r.org_id, r.source_event_id)
         WHERE e.payload->>'membershipId' = $1 AND r.state = 'READY'",
    )
    .bind(id.to_string())
    .fetch_one(&env.f.db.pool)
    .await
    .unwrap();
    assert_eq!(version, second);
}

/// Сдвиг срока заморозкой меняет дату обнаружения, а снятие использует новое окончание.
#[tokio::test]
async fn freeze_and_unfreeze_reopen_expiration_episode_using_adjusted_end() {
    let env = Env::new().await;
    let id = env.issue(env.f.client().await.unwrap(), |_| {}).await;
    let nov = |day| date(2026, 11, day);
    env.at(nov(16));
    env.pass().await;
    assert_eq!(
        env.expiration(id).await,
        (Some(env.clock.now().to_sqlx()), 1, 0)
    );

    let actor = Actor::Employee(&env.f.ctx);
    let mut tx = env.f.db.pool.begin().await.unwrap();
    memberships::by_id(actor, &mut tx, id)
        .await
        .unwrap()
        .freeze_manually(actor, &mut tx, nov(15), nov(17), "пауза", nov(15))
        .await
        .unwrap();
    tx.commit().await.unwrap();
    env.pass().await;
    assert_eq!(active(env.f.reload(id).await.unwrap()).end_date, nov(18));
    assert_eq!(env.expiration(id).await, (None, 1, 0));

    let mut tx = env.f.db.pool.begin().await.unwrap();
    let membership = active(memberships::by_id(actor, &mut tx, id).await.unwrap());
    let later = MembershipFixture::noon(nov(19)).unwrap();
    membership
        .report_expiration_if_due(actor, &mut tx, nov(19), later)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(env.expiration(id).await, (Some(later.to_sqlx()), 2, 0));

    let mut tx = env.f.db.pool.begin().await.unwrap();
    let membership = memberships::by_id(actor, &mut tx, id)
        .await
        .unwrap()
        .unfreeze_manually(actor, &mut tx, nov(16))
        .await
        .unwrap();
    assert_eq!(membership.end_date, nov(16));
    tx.commit().await.unwrap();
    env.pass().await;
    assert_eq!(env.expiration(id).await, (None, 2, 0));

    env.at(nov(17));
    env.pass().await;
    assert_eq!(
        env.expiration(id).await,
        (Some(env.clock.now().to_sqlx()), 3, 0)
    );
}
