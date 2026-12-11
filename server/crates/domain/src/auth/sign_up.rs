//! Регистрация организации и владельца — `DbAuth.signup` с `AuditAuth`: организация, пользователь, сотрудник-
//! владелец, филиал и зал, стартовые справочники (`DefaultAttendanceLabels`, `DefaultLeadSources`,
//! `seedCashArticles`), настройки отображения, подтверждение почты, аудит и стартовый процесс — одной транзакцией.

use athletica_core::auth::{BranchAccess, EmployeeActor, EmployeeCtx};
use athletica_core::clock::Clock;
use athletica_core::errors::{AppError, OnViolation};
use athletica_core::ids::{
    AttendanceLabelId, BranchId, EmployeeId, HallId, LeadSourceId, OrgId, UserId,
};
use athletica_core::lang::Lang;
use athletica_core::money::Currency;
use athletica_core::values::NonBlankName;
use i18n::auth::{
    DEFAULT_ATTENDANCE_LABELS, DEFAULT_BRANCH_NAME, DEFAULT_HALL_NAME, DEFAULT_LEAD_SOURCES,
    INVALID_REGISTRATION_EMAIL, SEED_CASH_ARTICLES,
};
use jiff::Timestamp;
use sqlx::{PgConnection, Postgres, Transaction};

use super::{AuthUser, audit, email_verifications};
use crate::audit::AuditAction;
use crate::business_processes::templates::install_default_process;
use crate::passwords::password_hash;

/// Данные регистрации новой организации и её владельца — `SignUp`.
#[derive(Debug, Clone)]
pub struct SignUp {
    /// Название организации.
    pub company_name: NonBlankName,
    /// Имя владельца.
    pub user_name: NonBlankName,
    /// Логин владельца — адрес электронной почты.
    pub login: String,
    /// Пароль владельца в открытом виде.
    pub password: String,
    /// Часовой пояс организации.
    pub timezone: String,
    /// Валюта организации; фиксируется на регистрации.
    pub currency: Currency,
}

/// Регистрирует организацию и владельца по [request] с текстами на языке [lang] и ставит письмо подтверждения
/// почты со ссылкой на [crm_public_url]; срок ссылки — от системного момента [now]. Негодный логин —
/// `INVALID_EMAIL`, занятый — `USER_ALREADY_REGISTERED`. [client_ip] попадает в журнал действий.
/// Стартовый процесс публикуется в той же [tx] по времени [clock].
pub async fn sign_up(
    tx: &mut Transaction<'_, Postgres>,
    request: &SignUp,
    lang: Lang,
    client_ip: Option<&str>,
    now: Timestamp,
    crm_public_url: &str,
    clock: &dyn Clock,
) -> Result<AuthUser, AppError> {
    athletica_core::ensure!(
        valid_registration_email(&request.login),
        "INVALID_EMAIL",
        INVALID_REGISTRATION_EMAIL.get(lang)
    );
    let user = AuthUser {
        id: UserId::generate(),
        org_id: OrgId::generate(),
        branch_id: BranchId::generate(),
        employee_id: EmployeeId::generate(),
        username: request.login.clone(),
    };
    sqlx::query("INSERT INTO organizations (id, name, timezone, currency) VALUES ($1, $2, $3, $4)")
        .bind(user.org_id)
        .bind(request.company_name.as_str())
        .bind(&request.timezone)
        .bind(request.currency.code())
        .execute(&mut **tx)
        .await
        .on_violation("ck_organizations_timezone", || {
            AppError::domain("INVALID_TIMEZONE", "Неизвестный часовой пояс")
        })?;
    sqlx::query("INSERT INTO users (id, login, password_hash) VALUES ($1, $2, $3)")
        .bind(user.id)
        .bind(&request.login)
        .bind(password_hash(&request.password)?)
        .execute(&mut **tx)
        .await
        .on_violation("users_login_key", || {
            AppError::domain(
                "USER_ALREADY_REGISTERED",
                "Пользователь с таким логином уже зарегистрирован",
            )
        })?;
    sqlx::query(
        "INSERT INTO employees (id, user_id, org_id, name, is_owner) VALUES ($1, $2, $3, $4, true)",
    )
    .bind(user.employee_id)
    .bind(user.id)
    .bind(user.org_id)
    .bind(request.user_name.as_str())
    .execute(&mut **tx)
    .await?;
    sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, $3)")
        .bind(user.branch_id)
        .bind(user.org_id)
        .bind(DEFAULT_BRANCH_NAME.get(lang))
        .execute(&mut **tx)
        .await?;
    sqlx::query("INSERT INTO halls (id, org_id, branch_id, name) VALUES ($1, $2, $3, $4)")
        .bind(HallId::generate())
        .bind(user.org_id)
        .bind(user.branch_id)
        .bind(DEFAULT_HALL_NAME.get(lang))
        .execute(&mut **tx)
        .await?;
    seed_reference_data(tx, user.org_id, lang).await?;
    sqlx::query(
        "INSERT INTO user_display_settings (user_id, settings) VALUES ($1, '{}') ON CONFLICT DO NOTHING",
    )
    .bind(user.id)
    .execute(&mut **tx)
    .await?;
    email_verifications::register(
        tx,
        &user,
        request.user_name.as_str(),
        lang,
        now,
        crm_public_url,
    )
    .await?;
    audit(
        tx,
        user.org_id,
        user.id,
        &user.username,
        AuditAction::AuthSignup,
        client_ip,
        None,
    )
    .await?;
    let owner = EmployeeCtx {
        lang,
        org_id: user.org_id,
        currency: request.currency,
        user_id: user.id,
        branch_id: user.branch_id,
        username: user.username.clone(),
        client_ip: client_ip.map(str::to_owned),
        employee: EmployeeActor {
            id: user.employee_id,
            name: request.user_name.as_str().to_owned(),
            is_owner: true,
            is_active: true,
            permissions: Default::default(),
            available_branches: BranchAccess::All,
        },
        session_id: None,
    };
    install_default_process(&owner, tx, clock.now()).await?;
    Ok(user)
}

/// Стартовые справочники организации [org_id] на языке [lang]: метки посещаемости по порядку, источники
/// клиентов и статьи ДДС; дальше организация правит их сама.
async fn seed_reference_data(
    tx: &mut PgConnection,
    org_id: OrgId,
    lang: Lang,
) -> Result<(), AppError> {
    for (position, (name, present)) in (1i32..).zip(DEFAULT_ATTENDANCE_LABELS) {
        sqlx::query(
            "INSERT INTO attendance_labels (id, org_id, name, scope, position)
             VALUES ($1, $2, $3, $4::attendance_label_scope, $5)",
        )
        .bind(AttendanceLabelId::generate())
        .bind(org_id)
        .bind(name.get(lang))
        .bind(if present { "present" } else { "absent" })
        .bind(position)
        .execute(&mut *tx)
        .await?;
    }
    for (name, description) in DEFAULT_LEAD_SOURCES {
        sqlx::query(
            "INSERT INTO lead_sources (id, org_id, name, description) VALUES ($1, $2, $3, $4)",
        )
        .bind(LeadSourceId::generate())
        .bind(org_id)
        .bind(name.get(lang))
        .bind(description.get(lang))
        .execute(&mut *tx)
        .await?;
    }
    for (name, income, system_code) in SEED_CASH_ARTICLES {
        sqlx::query(
            "INSERT INTO cash_articles (org_id, name, direction, system_code) VALUES ($1, $2, $3, $4)",
        )
        .bind(org_id)
        .bind(name.get(lang))
        .bind(if income { "income" } else { "expense" })
        .bind(system_code)
        .execute(&mut *tx)
        .await?;
    }
    Ok(())
}

/// Годится ли [login] логином регистрации, как в Kotlin: не длиннее 254 знаков UTF-16, без CR и LF, и jakarta
/// `InternetAddress(login, true)` с `validate()` принимает его как один адрес, равный [login]. Перенос
/// `checkAddress` с `validate = true`: локальная часть без спецсимволов RFC 822 (кроме точки и кавычек целиком),
/// домен — буквы, цифры, `-`, `.` или литерал `[...]`.
pub fn valid_registration_email(login: &str) -> bool {
    if login.encode_utf16().count() > 254 || login.contains(['\r', '\n']) {
        return false;
    }
    let s: Vec<char> = login.chars().collect();
    let len = s.len();
    // shortcut: route-addr (`@a:x@y`) и группы (`g:x@y;`) InternetAddress разбирает иначе — здесь они негодны
    let mut c = None;
    let mut inquote = false;
    let mut at = None;
    for i in 0..len {
        let lastc = c;
        let ch = s[i];
        c = Some(ch);
        if ch == '\\' || lastc == Some('\\') {
            continue;
        }
        if ch == '"' {
            if inquote {
                if i + 1 < len && s[i + 1] != '@' {
                    return false;
                }
                inquote = false;
            } else {
                if i != 0 {
                    return false;
                }
                inquote = true;
            }
            continue;
        }
        if inquote {
            continue;
        }
        if ch == '.' && (i == 0 || lastc == Some('.')) {
            return false;
        }
        if ch == '@' {
            if i == 0 || lastc == Some('.') {
                return false;
            }
            at = Some(i);
            break;
        }
        if ch <= ' ' || ch == '\u{7f}' || "()<>,;:\\\"[]@".contains(ch) {
            return false;
        }
    }
    let Some(at) = at.filter(|_| !inquote) else {
        return false;
    };
    let start = at + 1;
    if start >= len || s[start] == '.' {
        return false;
    }
    let mut inliteral = false;
    let mut lastc = '@';
    for (i, &ch) in s.iter().enumerate().skip(start) {
        if ch == '[' {
            if i != start {
                return false;
            }
            inliteral = true;
        } else if ch == ']' {
            if i != len - 1 {
                return false;
            }
            inliteral = false;
        } else if ch <= ' ' || ch == '\u{7f}' {
            return false;
        } else if !inliteral {
            // Character.isLetterOrDigit над UTF-16: символ вне BMP — суррогаты, не буквы
            let letter_or_digit = u32::from(ch) <= 0xFFFF && ch.is_alphanumeric();
            if !(letter_or_digit || ch == '-' || ch == '.') || (ch == '.' && lastc == '.') {
                return false;
            }
        }
        lastc = ch;
    }
    !inliteral && lastc != '.'
}

#[cfg(test)]
mod tests {
    use super::*;
    use athletica_core::clock::SystemClock;
    use athletica_core::testing::TestDb;
    use sqlx::types::Json;

    use crate::business_processes::{
        PublishedDefinition,
        nodes::{PublishedNode, TaskAssignee},
        templates::Template,
    };

    fn request(login: &str) -> SignUp {
        SignUp {
            company_name: NonBlankName::try_from("Acme".to_owned()).unwrap(),
            user_name: NonBlankName::try_from("John".to_owned()).unwrap(),
            login: login.into(),
            password: "password123".into(),
            timezone: "UTC".into(),
            currency: Currency::Rub,
        }
    }

    async fn signed_up(db: &TestDb, login: &str, lang: Lang) -> Result<AuthUser, AppError> {
        let mut tx = db.pool.begin().await.unwrap();
        let user = sign_up(
            &mut tx,
            &request(login),
            lang,
            Some("10.0.0.1"),
            Timestamp::now(),
            "https://app.example.com",
            &SystemClock,
        )
        .await?;
        tx.commit().await.unwrap();
        Ok(user)
    }

    async fn rows(db: &TestDb, sql: &str, org: OrgId) -> Vec<(String, String)> {
        sqlx::query_as(sql)
            .bind(org)
            .fetch_all(&db.pool)
            .await
            .unwrap()
    }

    #[test]
    fn registration_email_follows_internet_address() {
        let valid = [
            "user@example.com",
            "anna+crm@example.com",
            "first.last@sub.example.ru",
            "\"a b\"@example.com",
            "a@[192.168.0.1]",
            "иван@пример.рф",
        ];
        valid
            .iter()
            .for_each(|it| assert!(valid_registration_email(it), "{it}"));
        let invalid = [
            "not-an-email",
            "",
            "@example.com",
            "a@",
            ".a@example.com",
            "a.@example.com",
            "a..b@example.com",
            "a@.example.com",
            "a@example.com.",
            "a@example..com",
            "a b@example.com",
            "a@exa mple.com",
            "Name <a@example.com>",
            "a@example.com, b@example.com",
            "a@b@example.com",
            "a@example.com\n",
            "x\"a\"@example.com",
            "\"a\"b@example.com",
            "\"unterminated@example.com",
            "a@[1.2.3.4",
            "a@x[1]",
            "a@exa_mple.com",
            "a@𝐀.com",
        ];
        invalid
            .iter()
            .for_each(|it| assert!(!valid_registration_email(it), "{it}"));
        let long = format!("{}@example.com", "a".repeat(242));
        assert!(valid_registration_email(&long));
        assert!(!valid_registration_email(&format!("a{long}")));
    }

    #[tokio::test]
    async fn sign_up_creates_owner_branch_hall_and_localized_reference_data() {
        let db = TestDb::new().await.unwrap();
        let user = signed_up(&db, "user@example.com", Lang::Ru).await.unwrap();
        let owner: (String, bool, bool) = sqlx::query_as(
            "SELECT e.name, e.is_owner, e.all_branches_access FROM employees e WHERE e.id = $1 AND e.user_id = $2 AND e.org_id = $3",
        )
        .bind(user.employee_id)
        .bind(user.id)
        .bind(user.org_id)
        .fetch_one(&db.pool)
        .await
        .unwrap();
        assert_eq!(owner.0, "John");
        assert!(owner.1);
        let branch: String =
            sqlx::query_scalar("SELECT name FROM branches WHERE id = $1 AND org_id = $2")
                .bind(user.branch_id)
                .bind(user.org_id)
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert_eq!(branch, "Основной");
        let hall: String = sqlx::query_scalar("SELECT name FROM halls WHERE branch_id = $1")
            .bind(user.branch_id)
            .fetch_one(&db.pool)
            .await
            .unwrap();
        assert_eq!(hall, "Основной");
        let labels = rows(
            &db,
            "SELECT name, scope::text FROM attendance_labels WHERE org_id = $1 ORDER BY position",
            user.org_id,
        )
        .await;
        assert_eq!(
            labels,
            [
                ("Опоздал", "present"),
                ("Ушёл раньше", "present"),
                ("Болеет", "absent"),
                ("Предупредил", "absent"),
                ("Прогул", "absent"),
            ]
            .map(|(a, b)| (a.to_owned(), b.to_owned()))
        );
        let sources = rows(
            &db,
            "SELECT name, description FROM lead_sources WHERE org_id = $1 ORDER BY name",
            user.org_id,
        )
        .await;
        assert_eq!(sources.len(), 10);
        assert!(sources.contains(&(
            "Рекомендация".into(),
            "Посоветовали друзья, знакомые или действующие клиенты".into()
        )));
        let articles = rows(
            &db,
            "SELECT name, direction || ':' || COALESCE(system_code, '') FROM cash_articles WHERE org_id = $1 ORDER BY name",
            user.org_id,
        )
        .await;
        assert_eq!(articles.len(), 10);
        assert!(articles.contains(&(
            "Поступления от клиентов".into(),
            "income:client_receipts".into()
        )));
        assert!(articles.contains(&("Возвраты клиентам".into(), "expense:client_refunds".into())));
        let settings: serde_json::Value =
            sqlx::query_scalar("SELECT settings FROM user_display_settings WHERE user_id = $1")
                .bind(user.id)
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert_eq!(settings, serde_json::json!({}));
        let audit: (String, String, Option<String>) =
            sqlx::query_as("SELECT username, action_type, ip_address FROM audit_logs WHERE action_type = 'auth_signup'")
                .fetch_one(&db.pool)
                .await
                .unwrap();
        assert_eq!(
            audit,
            (
                "user@example.com".into(),
                "auth_signup".into(),
                Some("10.0.0.1".into())
            )
        );
        let (emails, verifications): (i64, i64) = sqlx::query_as(
            "SELECT (SELECT COUNT(*) FROM org_emails), (SELECT COUNT(*) FROM user_email_verifications WHERE verified_at IS NULL)",
        )
        .fetch_one(&db.pool)
        .await
        .unwrap();
        assert_eq!((emails, verifications), (1, 1));
        let events: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM domain_events")
            .fetch_one(&db.pool)
            .await
            .unwrap();
        assert_eq!(events, 0, "регистрация доменных событий не ставит");
    }

    #[tokio::test]
    async fn sign_up_activates_one_process_with_an_unassigned_task() {
        type ProcessRow = (
            String,
            Option<String>,
            Option<i32>,
            Option<Json<PublishedDefinition>>,
        );
        let db = TestDb::new().await.unwrap();
        let user = signed_up(&db, "user@example.com", Lang::En).await.unwrap();
        let processes: Vec<ProcessRow> = sqlx::query_as(
                "SELECT p.name, p.template_key, v.version_number, v.definition
                 FROM business_processes p
                 LEFT JOIN business_process_bindings b ON b.org_id = p.org_id AND b.event_type = p.event_type
                 LEFT JOIN business_process_versions v ON v.org_id = p.org_id
                     AND v.process_id = p.id AND v.id = b.active_version_id
                 WHERE p.org_id = $1",
            )
            .bind(user.org_id)
            .fetch_all(&db.pool)
            .await
            .unwrap();
        let [(name, Some(key), Some(1), Some(Json(definition)))] = processes.as_slice() else {
            panic!("ожидался один процесс с активной первой версией: {processes:?}");
        };
        assert_eq!(name, Template::DEFAULT.name(Lang::En));
        assert_eq!(key, Template::DEFAULT.key());
        let assignees: Vec<_> = definition
            .nodes
            .iter()
            .filter_map(|node| match node {
                PublishedNode::TaskCreate { assignee, .. } => Some(assignee),
                _ => None,
            })
            .collect();
        assert_eq!(assignees, [&TaskAssignee::Unassigned]);
    }

    #[tokio::test]
    async fn english_sign_up_seeds_english_names() {
        let db = TestDb::new().await.unwrap();
        let user = signed_up(&db, "user@example.com", Lang::En).await.unwrap();
        let names = rows(
            &db,
            "SELECT b.name, h.name FROM branches b JOIN halls h ON h.branch_id = b.id WHERE b.org_id = $1",
            user.org_id,
        )
        .await;
        assert_eq!(names, vec![("Main".to_owned(), "Main".to_owned())]);
        let sources = rows(
            &db,
            "SELECT name, description FROM lead_sources WHERE org_id = $1 AND name = 'Other'",
            user.org_id,
        )
        .await;
        assert_eq!(sources[0].1, "Anything that does not fit the other sources");
        let rent: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM cash_articles WHERE org_id = $1 AND name = 'Rent' AND direction = 'expense'",
        )
        .bind(user.org_id)
        .fetch_one(&db.pool)
        .await
        .unwrap();
        assert_eq!(rent, 1);
    }

    #[tokio::test]
    async fn taken_login_and_invalid_email_are_rejected_without_changes() {
        let db = TestDb::new().await.unwrap();
        signed_up(&db, "user@example.com", Lang::Ru).await.unwrap();
        let taken = signed_up(&db, "user@example.com", Lang::Ru)
            .await
            .unwrap_err();
        assert_eq!(taken.code(), "USER_ALREADY_REGISTERED");
        let invalid = signed_up(&db, "not-an-email", Lang::En).await.unwrap_err();
        assert_eq!(invalid.to_string(), "INVALID_EMAIL: Enter a valid email");
        signed_up(&db, "other@example.com", Lang::Ru).await.unwrap();
        let orgs: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM organizations")
            .fetch_one(&db.pool)
            .await
            .unwrap();
        assert_eq!(orgs, 2);
    }
}
