//! Проекции раздела «Клиенты» — аналог `read/clients` (`DbClientListView`, `DbClientMedicalCertificateView`,
//! `MedicalCertificateRule`), `DbClientBalanceView`, `DbUnpaidSessionsView.byClient` и сборки списка заметок
//! в `ClientNotesRoutes`.
//!
//! Список клиентов — один SQL страницы и отдельный `COUNT`: фильтры, сортировка и пагинация — в SQL; признаки
//! абонементов на «сегодня» выводит общее правило [`ActiveStatus`], а не SQL.

use api::generated::models::{
    ClientContactSchema, ClientGroup, ClientListItem, ClientListMembership,
    ClientListMembershipState, ClientListMembershipStateActive, ClientListMembershipStateInactive,
    ClientListResponse, ClientNoteSchema, ClientNotesListResponse, ClientState,
    MedicalCertificateFilter, MedicalCertificateStateSchema, MedicalCertificateStateSchemaExpired,
    MedicalCertificateStateSchemaMissing, MedicalCertificateStateSchemaValid, PerformedBy,
    UnpaidSessionSchema, UnpaidSessionsResponse,
};
use athletica_core::auth::EmployeeCtx;
use athletica_core::customfields::CustomFieldValue;
use athletica_core::enums::{ActivationMode, Gender};
use athletica_core::errors::AppError;
use athletica_core::ids::{
    ClientId, ClientNoteId, EmployeeId, GroupId, MembershipId, SessionId, UploadId,
};
use athletica_core::money::Money;
use athletica_core::period::DateRange;
use athletica_core::subscription::ActiveStatus;
use athletica_core::time::{Instant, LocalDate, LocalTime};
use athletica_core::values::ClientNoteText;
use i18n::clients::CLIENT_NOT_FOUND;
use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use rust_decimal::Decimal;
use serde::Deserialize;
use sqlx::postgres::PgArguments;
use sqlx::types::Json;
use sqlx::{Arguments, PgConnection, Postgres};

use crate::uploads::UploadRow;

/// Справка «скоро закончится», если до последнего дня осталось меньше стольких дней.
pub const EXPIRING_SOON_DAYS: i32 = 14;

/// Колонка сортировки списка клиентов — `ClientSortColumn`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientSortColumn {
    /// По имени.
    Name,
    /// По балансу.
    Balance,
    /// По дате рождения.
    Birthday,
    /// По месяцу и дню относительно начала диапазона дней рождения.
    NextBirthday,
    /// По последнему дню действия справки; без справки — в конце.
    MedicalCertificate,
}

/// Критерий сортировки списка клиентов.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientSortCriterion {
    /// Колонка.
    pub column: ClientSortColumn,
    /// По возрастанию.
    pub ascending: bool,
}

/// Параметры страницы списка клиентов — `ClientListQuery`; значения уже нормализованы вызывающим слоем.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientListQuery {
    /// «Сегодня» организации: дата признаков абонементов и справок.
    pub today: Date,
    /// Собирать абонементы и число неоплаченных занятий; выгрузка их не выводит и отключает.
    pub with_memberships: bool,
    /// Архивные клиенты вместо активных.
    pub archived: bool,
    /// Поиск по имени (подстрока без учёта регистра) или телефону (цифры без форматирования).
    pub search: Option<String>,
    /// Фильтр по полу.
    pub gender: Option<Gender>,
    /// Только клиенты с отрицательным балансом.
    pub has_debt: bool,
    /// Только клиенты без активной группы.
    pub no_group: bool,
    /// Только участники группы.
    pub group_id: Option<GroupId>,
    /// Диапазон дней рождения по месяцу и дню.
    pub birthday: Option<DateRange>,
    /// Фильтр по справке; при выключенной настройке не действует.
    pub medical_certificate: Option<MedicalCertificateFilter>,
    /// Критерии сортировки в порядке приоритета.
    pub sort: Vec<ClientSortCriterion>,
    /// Размер страницы; `None` — все клиенты (выгрузка).
    pub limit: Option<i32>,
    /// Смещение от начала выборки.
    pub offset: i32,
}

impl ClientListQuery {
    /// Запрос со значениями по умолчанию Kotlin на дату [today]: активные клиенты по имени, страница 50.
    pub fn on(today: Date) -> Self {
        Self {
            today,
            with_memberships: true,
            archived: false,
            search: None,
            gender: None,
            has_debt: false,
            no_group: false,
            group_id: None,
            birthday: None,
            medical_certificate: None,
            sort: vec![ClientSortCriterion {
                column: ClientSortColumn::Name,
                ascending: true,
            }],
            limit: Some(50),
            offset: 0,
        }
    }

    /// Нужны ли балансы всех клиентов: фильтр по долгу и сортировка по балансу смотрят на всех, а для страницы
    /// баланс считается только по её клиентам.
    fn needs_all_balances(&self) -> bool {
        self.has_debt
            || self
                .sort
                .iter()
                .any(|it| it.column == ClientSortColumn::Balance)
    }

    /// CTE балансов всех клиентов, если они нужны.
    fn balance_cte(&self) -> &'static str {
        if self.needs_all_balances() {
            BAL_CTE
        } else {
            ""
        }
    }

    /// Блок FROM/WHERE с фильтрами, общий для страницы и счётчика, с условием справки.
    fn selection(&self) -> String {
        let bal_join = if self.needs_all_balances() {
            "LEFT JOIN bal b ON b.client_id = c.id"
        } else {
            ""
        };
        let debt = if self.has_debt {
            "AND COALESCE(b.balance_after, 0) < 0"
        } else {
            ""
        };
        let certificate = self
            .medical_certificate
            .map(|it| {
                format!(
                    "AND (NOT COALESCE(mcs.enabled, false) OR {})",
                    certificate_condition(it)
                )
            })
            .unwrap_or_default();
        format!(
            "{}\n{certificate}",
            FROM_WHERE
                .replace("/*bal-join*/", bal_join)
                .replace("/*has-debt*/", debt)
                .replace("/*md*/", BIRTHDAY_MD)
        )
    }
}

/// Условие фильтра справки [filter] по строке `mc` на дату `$2` — `MedicalCertificateRule.sql`.
fn certificate_condition(filter: MedicalCertificateFilter) -> String {
    match filter {
        MedicalCertificateFilter::Missing => "mc.valid_until IS NULL".into(),
        MedicalCertificateFilter::Expiring => format!(
            "(mc.valid_until >= $2::date AND mc.valid_until < $2::date + {EXPIRING_SOON_DAYS})"
        ),
        MedicalCertificateFilter::Expired => "mc.valid_until < $2::date".into(),
        MedicalCertificateFilter::Pending => "mc.pending_upload_id IS NOT NULL".into(),
    }
}

/// Состояние справки со сроком [valid_until] на дату [today] — `MedicalCertificateRule.state`.
pub fn certificate_state(valid_until: Option<Date>, today: Date) -> MedicalCertificateStateSchema {
    match valid_until {
        None => MedicalCertificateStateSchema::Missing(MedicalCertificateStateSchemaMissing {}),
        Some(until) if until < today => {
            MedicalCertificateStateSchema::Expired(MedicalCertificateStateSchemaExpired {
                until: LocalDate(until),
            })
        }
        Some(until) => MedicalCertificateStateSchema::Valid(MedicalCertificateStateSchemaValid {
            until: LocalDate(until),
            expiring_soon: (until - today).get_days() < EXPIRING_SOON_DAYS,
        }),
    }
}

/// День рождения клиента как целое MMDD (месяц × 100 + день), без учёта года.
const BIRTHDAY_MD: &str =
    "(EXTRACT(MONTH FROM c.birthday)::int * 100 + EXTRACT(DAY FROM c.birthday)::int)";

/// Балансы главной книги по каждому клиенту организации `$1`.
const BAL_CTE: &str = "WITH bal AS (
    SELECT a.client_id, -SUM(p.amount) AS balance_after
    FROM ledger_accounts a JOIN ledger_postings p ON p.account_id = a.id
    WHERE a.org_id = $1 AND a.kind IN ('advance', 'receivable')
    GROUP BY a.client_id
)
";

/// Баланс одного клиента `c` — для страницы без отбора и сортировки по балансу.
const CLIENT_BALANCE_SQL: &str = "(SELECT -COALESCE(SUM(p.amount), 0)
   FROM ledger_accounts a JOIN ledger_postings p ON p.account_id = a.id
  WHERE a.org_id = c.org_id AND a.client_id = c.id AND a.kind IN ('advance', 'receivable'))";

/// Абонементы клиента и число неоплаченных занятий в группах филиала `$11`: действующие, «к закрытию»
/// (то же определение, что [`ActiveStatus::close_pending`]), неактивированные.
const MEMBERSHIPS_SQL: &str = "(SELECT COALESCE(jsonb_agg(jsonb_build_object(
            'id', m.id, 'name', m.name, 'state', m.state,
            'activationMode', m.activation_mode, 'activateOn', m.activate_on,
            'startDate', m.start_date, 'endDate', m.end_date,
            'sessionsTotal', m.sessions_total, 'sessionsRemaining', m.sessions_remaining)
          ORDER BY CASE
                       WHEN m.state = 'INACTIVE' THEN 2
                       WHEN m.end_date < $2 OR m.sessions_remaining <= 0 THEN 1
                       ELSE 0
                   END,
                   m.end_date NULLS LAST, m.issued_on, m.created_at, m.id), '[]'::jsonb)
   FROM memberships m
  WHERE m.client_id = c.id AND m.org_id = c.org_id
    AND m.state IN ('ACTIVE', 'INACTIVE')) AS memberships,
(SELECT COUNT(*)::int
   FROM session_attendance a
   JOIN sessions s ON s.id = a.session_id
   JOIN groups g ON g.id = s.group_id AND g.branch_id = $11
  WHERE a.client_id = c.id AND a.presence = 'present'
    AND s.org_id = c.org_id AND s.status = 'completed'
    AND NOT EXISTS (SELECT 1 FROM membership_debits d
                     WHERE d.session_id = s.id AND d.client_id = c.id
                       AND d.reversed_at IS NULL)) AS unpaid_sessions";

/// FROM/WHERE с фильтрами `$1`, `$3`–`$10`; присоединение балансов и условие долга подставляет
/// [`ClientListQuery::selection`].
const FROM_WHERE: &str = "FROM clients c
/*bal-join*/
LEFT JOIN client_medical_certificates mc ON mc.client_id = c.id AND mc.org_id = c.org_id
LEFT JOIN medical_certificate_settings mcs ON mcs.org_id = c.org_id
WHERE c.org_id = $1
  AND c.state = $3::client_state
  AND ($4::gender IS NULL OR c.gender = $4::gender)
  /*has-debt*/
  AND (NOT $5 OR NOT EXISTS (
        SELECT 1 FROM enrollments e2 WHERE e2.client_id = c.id AND e2.left_at IS NULL))
  AND ($6::uuid IS NULL OR EXISTS (
        SELECT 1 FROM enrollments e3
         WHERE e3.client_id = c.id AND e3.left_at IS NULL AND e3.group_id = $6::uuid))
  AND (
    $7::text IS NULL
    OR c.name ILIKE '%' || $7 || '%'
    OR ($8::text IS NOT NULL AND EXISTS (
        SELECT 1
        FROM (
            SELECT regexp_replace(pc.value, '[^0-9]', '', 'g') AS digits
            FROM client_contacts pc
            WHERE pc.client_id = c.id AND pc.type = 'PHONE'
        ) phones
        WHERE CASE
                  WHEN length(phones.digits) = 11 AND left(phones.digits, 1) = '8'
                      THEN '7' || substr(phones.digits, 2)
                  ELSE phones.digits
              END LIKE '%' || $8 || '%'))
  )
  AND (
    $9::int IS NULL
    OR (
        c.birthday IS NOT NULL
        AND (
            ($9::int <= $10::int AND /*md*/ BETWEEN $9::int AND $10::int)
            OR ($9::int > $10::int AND (/*md*/ >= $9::int OR /*md*/ <= $10::int))
        )
    )
  )";

/// Строка страницы списка клиентов.
#[derive(sqlx::FromRow)]
struct ClientListRow {
    /// Идентификатор.
    id: ClientId,
    /// Имя.
    name: String,
    /// Аватарка.
    avatar_id: Option<UploadId>,
    /// День рождения.
    birthday: Option<jiff_sqlx::Date>,
    /// Пол.
    gender: Gender,
    /// Кастомные поля.
    custom_fields: Json<Vec<CustomFieldValue>>,
    /// В архиве.
    archived: bool,
    /// Баланс.
    balance: Decimal,
    /// Текущие группы по названию.
    groups: Json<Vec<ClientGroup>>,
    /// Контакты в порядке хранения.
    contacts: Json<Vec<ClientContactSchema>>,
    /// Настройка справок включена.
    mc_enabled: bool,
    /// Последний день справки.
    mc_valid_until: Option<jiff_sqlx::Date>,
    /// Есть справка на проверке.
    mc_pending: bool,
    /// Абонементы в порядке SQL.
    memberships: Json<Vec<MembershipRow>>,
    /// Неоплаченные занятия в группах филиала.
    unpaid_sessions: i32,
}

/// Абонемент из JSON-массива страницы в сыром виде таблицы `memberships`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MembershipRow {
    /// Идентификатор.
    id: MembershipId,
    /// Название.
    name: String,
    /// Сохранённое состояние: `ACTIVE` или `INACTIVE`.
    state: String,
    /// Режим активации.
    activation_mode: ActivationMode,
    /// Дата активации для режима «с даты».
    activate_on: Option<LocalDate>,
    /// Дата начала; у неактивированного — `None`.
    start_date: Option<LocalDate>,
    /// Дата окончания; у неактивированного — `None`.
    end_date: Option<LocalDate>,
    /// Всего занятий; `None` — безлимит.
    sessions_total: Option<i32>,
    /// Остаток занятий; `None` — безлимит.
    sessions_remaining: Option<i32>,
}

impl MembershipRow {
    /// Абонемент ответа с признаками на дату [today].
    fn into_membership(self, today: Date) -> ClientListMembership {
        let state = match (self.state.as_str(), self.start_date, self.end_date) {
            ("ACTIVE", Some(start), Some(end)) => {
                let status = ActiveStatus::of(start.0, end.0, self.sessions_remaining, today);
                ClientListMembershipState::Active(ClientListMembershipStateActive {
                    start_date: start,
                    end_date: end,
                    term_position: status.term_position,
                    ending_soon: status.ending_soon,
                    close_pending: status.close_pending,
                })
            }
            _ => ClientListMembershipState::Inactive(ClientListMembershipStateInactive {
                activation_mode: self.activation_mode,
                activate_on: self.activate_on,
            }),
        };
        ClientListMembership {
            id: self.id,
            name: self.name,
            sessions_total: self.sessions_total,
            sessions_remaining: self.sessions_remaining,
            state,
        }
    }
}

/// Страница клиентов организации [ctx] по [query] с общим числом совпадений.
pub async fn client_list(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    query: &ClientListQuery,
) -> Result<ClientListResponse, AppError> {
    let count_sql = format!(
        "{}SELECT COUNT(*)\n{}",
        query.balance_cte(),
        query.selection()
    );
    let total: i64 = sqlx::query_scalar_with(&count_sql, filter_args(ctx, query)?)
        .fetch_one(&mut *conn)
        .await?;
    if total == 0 {
        return Ok(ClientListResponse {
            clients: Vec::new(),
            total: 0,
        });
    }
    let mut args = filter_args(ctx, query)?;
    add(&mut args, ctx.branch_id)?;
    if let Some(limit) = query.limit {
        add(&mut args, i64::from(limit))?;
        add(&mut args, i64::from(query.offset))?;
    }
    let rows: Vec<ClientListRow> = sqlx::query_as_with(&page_sql(query), args)
        .fetch_all(&mut *conn)
        .await?;
    let clients = rows
        .into_iter()
        .map(|row| list_item(ctx, row, query.today))
        .collect::<Result<_, _>>()?;
    Ok(ClientListResponse {
        clients,
        total: i32::try_from(total).unwrap_or(i32::MAX),
    })
}

/// SQL страницы: колонки, порядок и пагинация `$12`/`$13`.
fn page_sql(query: &ClientListQuery) -> String {
    let order = query
        .sort
        .iter()
        .flat_map(|criterion| {
            let direction = if criterion.ascending { "ASC" } else { "DESC" };
            let columns: Vec<String> = match criterion.column {
                ClientSortColumn::Name => vec!["c.name".into()],
                ClientSortColumn::Balance => vec!["balance".into()],
                ClientSortColumn::Birthday => vec!["c.birthday".into()],
                ClientSortColumn::MedicalCertificate => vec!["mc.valid_until".into()],
                ClientSortColumn::NextBirthday => {
                    vec![format!("({BIRTHDAY_MD} < $9::int)"), BIRTHDAY_MD.into()]
                }
            };
            columns
                .into_iter()
                .map(move |it| format!("{it} {direction} NULLS LAST"))
        })
        .chain(std::iter::once("c.id ASC".to_owned()))
        .collect::<Vec<_>>()
        .join(", ");
    let balance = if query.needs_all_balances() {
        "COALESCE(b.balance_after, 0)"
    } else {
        CLIENT_BALANCE_SQL
    };
    let memberships = if query.with_memberships {
        MEMBERSHIPS_SQL
    } else {
        "'[]'::jsonb AS memberships, 0 AS unpaid_sessions"
    };
    let limit = if query.limit.is_some() {
        "LIMIT $12 OFFSET $13"
    } else {
        ""
    };
    format!(
        "{}SELECT
            c.id, c.name, c.avatar_id, c.birthday, c.gender, c.custom_fields, c.state = 'ARCHIVED' AS archived,
            {balance} AS balance,
            (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', g.id, 'name', g.name) ORDER BY g.name), '[]'::jsonb)
               FROM enrollments e JOIN groups g ON g.id = e.group_id
              WHERE e.client_id = c.id AND e.left_at IS NULL) AS groups,
            (SELECT COALESCE(jsonb_agg(jsonb_build_object('id', cc.id, 'type', cc.type, 'value', cc.value, 'label', cc.label, 'isPrimary', cc.is_primary) ORDER BY cc.position), '[]'::jsonb)
               FROM client_contacts cc
              WHERE cc.client_id = c.id AND cc.org_id = c.org_id) AS contacts,
            COALESCE(mcs.enabled, false) AS mc_enabled, mc.valid_until AS mc_valid_until,
            mc.pending_upload_id IS NOT NULL AS mc_pending,
            {memberships}
        {}
        ORDER BY {order}
        {limit}",
        query.balance_cte(),
        query.selection(),
    )
}

/// Параметры `$1`–`$10`, общие для страницы и счётчика. День рождения — целое MMDD (месяц × 100 + день):
/// числовое сравнение сохраняет порядок дат внутри года.
fn filter_args(ctx: &EmployeeCtx, filter: &ClientListQuery) -> Result<PgArguments, AppError> {
    let md = |date: Date| i32::from(date.month()) * 100 + i32::from(date.day());
    let state = if filter.archived {
        "ARCHIVED"
    } else {
        "ACTIVE"
    };
    let mut args = PgArguments::default();
    add(&mut args, ctx.org_id)?;
    add(&mut args, filter.today.to_sqlx())?;
    add(&mut args, state)?;
    add(&mut args, filter.gender)?;
    add(&mut args, filter.no_group)?;
    add(&mut args, filter.group_id)?;
    add(&mut args, filter.search.clone())?;
    add(&mut args, filter.search.as_deref().and_then(phone_digits))?;
    add(&mut args, filter.birthday.map(|it| md(it.from)))?;
    add(&mut args, filter.birthday.map(|it| md(it.to)))?;
    Ok(args)
}

/// Добавляет параметр [value] к [args].
fn add<'q, T>(args: &mut PgArguments, value: T) -> Result<(), AppError>
where
    T: 'q + sqlx::Encode<'q, Postgres> + sqlx::Type<Postgres>,
{
    args.add(value)
        .map_err(|err| AppError::Internal(anyhow::anyhow!(err)))
}

/// Цифры поиска для поиска по телефону, приведённые как телефоны в SQL (11 цифр с ведущей `8` → ведущая `7`);
/// `None`, если цифр меньше трёх — это не номер.
fn phone_digits(search: &str) -> Option<String> {
    let digits: String = search.chars().filter(char::is_ascii_digit).collect();
    if digits.len() < 3 {
        None
    } else if digits.len() == 11 && digits.starts_with('8') {
        Some(format!("7{}", &digits[1..]))
    } else {
        Some(digits)
    }
}

/// Элемент списка из строки [row]; признаки абонементов и справки — на дату [today].
fn list_item(
    ctx: &EmployeeCtx,
    row: ClientListRow,
    today: Date,
) -> Result<ClientListItem, AppError> {
    Ok(ClientListItem {
        id: row.id,
        name: row.name,
        avatar_id: row.avatar_id,
        birthday: row.birthday.map(|it| LocalDate(it.to_jiff())),
        gender: row.gender,
        groups: row.groups.0,
        balance: Money::from_db(row.balance, ctx.currency)?,
        custom_fields: row.custom_fields.0,
        contacts: row.contacts.0,
        state: if row.archived {
            ClientState::Archived
        } else {
            ClientState::Active
        },
        memberships: row
            .memberships
            .0
            .into_iter()
            .map(|it| it.into_membership(today))
            .collect(),
        unpaid_sessions: row.unpaid_sessions,
        medical_certificate: row
            .mc_enabled
            .then(|| certificate_state(row.mc_valid_until.map(|it| it.to_jiff()), today)),
        medical_certificate_pending: row.mc_enabled && row.mc_pending,
    })
}

/// Справка клиента для карточки: состояние на «сегодня» организации и файлы. Свой тип вместо схемы: ссылки
/// на файлы подписывает объектное хранилище в реализации `XxxApi`.
#[derive(Debug, Clone, PartialEq)]
pub struct MedicalCertificateRow {
    /// Состояние справки.
    pub state: MedicalCertificateStateSchema,
    /// Файл документа текущей справки.
    pub document: Option<UploadRow>,
    /// Файл справки на проверке.
    pub pending: Option<UploadRow>,
}

/// Строка справки клиента с файлами.
#[derive(sqlx::FromRow)]
pub(crate) struct CertificateRow {
    /// Настройка справок включена.
    enabled: bool,
    /// Последний день справки.
    valid_until: Option<jiff_sqlx::Date>,
    /// «Сегодня» организации.
    today: jiff_sqlx::Date,
    /// Файл документа.
    d_id: Option<UploadId>,
    /// Ключ файла документа.
    d_key: Option<String>,
    /// Имя файла документа.
    d_name: Option<String>,
    /// Тип файла документа.
    d_type: Option<String>,
    /// Размер файла документа.
    d_size: Option<i64>,
    /// Файл на проверке.
    p_id: Option<UploadId>,
    /// Ключ файла на проверке.
    p_key: Option<String>,
    /// Имя файла на проверке.
    p_name: Option<String>,
    /// Тип файла на проверке.
    p_type: Option<String>,
    /// Размер файла на проверке.
    p_size: Option<i64>,
}

/// Выборка справки клиента `c` с файлами и «сегодня» организации на момент из параметра [now]
/// (`MedicalCertificateSql.SELECT`); условие на клиента дописывает проекция.
pub(crate) fn certificate_select(now: &str) -> String {
    format!(
        "SELECT COALESCE(s.enabled, false) AS enabled, mc.valid_until,
                (CAST({now} AS timestamptz) AT TIME ZONE o.timezone)::date AS today,
                du.id AS d_id, du.object_key AS d_key, du.original_name AS d_name, du.content_type AS d_type,
                du.size_bytes AS d_size,
                pu.id AS p_id, pu.object_key AS p_key, pu.original_name AS p_name, pu.content_type AS p_type,
                pu.size_bytes AS p_size
         FROM clients c
         JOIN organizations o ON o.id = c.org_id
         LEFT JOIN medical_certificate_settings s ON s.org_id = c.org_id
         LEFT JOIN client_medical_certificates mc ON mc.client_id = c.id AND mc.org_id = c.org_id
         LEFT JOIN client_docs cd ON cd.id = mc.doc_id
         LEFT JOIN uploads du ON du.id = cd.upload_id
         LEFT JOIN uploads pu ON pu.id = mc.pending_upload_id"
    )
}

/// Справка клиента [client_id] организации [ctx] с состоянием на дату момента [now] в поясе организации;
/// `None` — настройка «Медицинские справки» выключена или клиента нет.
pub async fn medical_certificate(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    client_id: ClientId,
    now: Timestamp,
) -> Result<Option<MedicalCertificateRow>, AppError> {
    let row: Option<CertificateRow> = sqlx::query_as(&format!(
        "{} WHERE c.id = $1 AND c.org_id = $2",
        certificate_select("$3")
    ))
    .bind(client_id)
    .bind(ctx.org_id)
    .bind(now.to_sqlx())
    .fetch_optional(conn)
    .await?;
    Ok(row.and_then(CertificateRow::into_certificate))
}

impl CertificateRow {
    /// Справка из строки; `None` — настройка «Медицинские справки» выключена.
    pub(crate) fn into_certificate(self) -> Option<MedicalCertificateRow> {
        let row = self;
        if !row.enabled {
            return None;
        }
        let upload = |id: Option<UploadId>, key, name, kind, size: Option<i64>| {
            Some(UploadRow {
                id: id?,
                object_key: key?,
                original_name: name?,
                content_type: kind?,
                size_bytes: size?,
            })
        };
        Some(MedicalCertificateRow {
            state: certificate_state(row.valid_until.map(|it| it.to_jiff()), row.today.to_jiff()),
            document: upload(row.d_id, row.d_key, row.d_name, row.d_type, row.d_size),
            pending: upload(row.p_id, row.p_key, row.p_name, row.p_type, row.p_size),
        })
    }
}

/// Баланс клиента [client_id] организации [ctx] по счетам аванса и долга; нет клиента — `CLIENT_NOT_FOUND`.
pub async fn client_balance(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    client_id: ClientId,
) -> Result<Money, AppError> {
    let balance: Option<Decimal> = sqlx::query_scalar(
        "SELECT -COALESCE(SUM(p.amount), 0) AS balance FROM clients c
         LEFT JOIN ledger_accounts a ON a.client_id = c.id AND a.org_id = c.org_id AND a.kind IN ('advance', 'receivable')
         LEFT JOIN ledger_postings p ON p.account_id = a.id
         WHERE c.id = $1 AND c.org_id = $2 GROUP BY c.id",
    )
    .bind(client_id)
    .bind(ctx.org_id)
    .fetch_optional(conn)
    .await?;
    let balance =
        athletica_core::ensure_some!(balance, "CLIENT_NOT_FOUND", CLIENT_NOT_FOUND.get(ctx.lang));
    Money::from_db(balance, ctx.currency)
}

/// Неоплаченные посещения клиента [client_id] в группах текущего филиала [ctx] (проведённые занятия с отметкой
/// «пришёл» без действующего списания), от старых к новым; нет клиента — `CLIENT_NOT_FOUND`.
pub async fn unpaid_sessions(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    client_id: ClientId,
) -> Result<UnpaidSessionsResponse, AppError> {
    let found: Option<i32> =
        sqlx::query_scalar("SELECT 1 FROM clients WHERE id = $1 AND org_id = $2")
            .bind(client_id)
            .bind(ctx.org_id)
            .fetch_optional(&mut *conn)
            .await?;
    athletica_core::ensure!(
        found.is_some(),
        "CLIENT_NOT_FOUND",
        CLIENT_NOT_FOUND.get(ctx.lang)
    );
    let rows: Vec<(SessionId, jiff_sqlx::Date, jiff_sqlx::Time, GroupId, String)> = sqlx::query_as(
        "SELECT s.id, s.date, s.start_time, g.id AS group_id, g.name AS group_name
         FROM session_attendance a
         JOIN sessions s ON s.id = a.session_id
         JOIN groups g ON g.id = s.group_id AND g.branch_id = $3
         WHERE a.client_id = $1 AND a.presence = 'present'
           AND s.org_id = $2 AND s.status = 'completed'
           AND NOT EXISTS (SELECT 1 FROM membership_debits d
                           WHERE d.session_id = s.id AND d.client_id = a.client_id
                             AND d.reversed_at IS NULL)
         ORDER BY s.date, s.start_time, s.id",
    )
    .bind(client_id)
    .bind(ctx.org_id)
    .bind(ctx.branch_id)
    .fetch_all(conn)
    .await?;
    let sessions = rows
        .into_iter()
        .map(
            |(session_id, date, start_time, group_id, group_name)| UnpaidSessionSchema {
                session_id,
                date: LocalDate(date.to_jiff()),
                start_time: LocalTime(start_time.to_jiff()),
                group_id,
                group_name,
            },
        )
        .collect();
    Ok(UnpaidSessionsResponse { sessions })
}

/// Строка заметки с именем автора.
type NoteRow = (
    ClientNoteId,
    EmployeeId,
    String,
    String,
    jiff_sqlx::Timestamp,
    Option<jiff_sqlx::Timestamp>,
);

/// Не удалённые заметки клиента [client_id] организации [ctx], новые первыми, с именами авторов (автора нет —
/// пустое имя); негодный текст в БД — `CLIENT_NOTE_TEXT_CORRUPTED`.
pub async fn client_notes(
    ctx: &EmployeeCtx,
    conn: &mut PgConnection,
    client_id: ClientId,
) -> Result<ClientNotesListResponse, AppError> {
    let rows: Vec<NoteRow> = sqlx::query_as(
        "SELECT n.id, n.author_id, COALESCE(e.name, ''), n.text, n.created_at, n.updated_at
         FROM client_notes n
         LEFT JOIN employees e ON e.id = n.author_id
         WHERE n.client_id = $1 AND n.org_id = $2 AND n.deleted_at IS NULL
         ORDER BY n.created_at DESC, n.id DESC",
    )
    .bind(client_id)
    .bind(ctx.org_id)
    .fetch_all(conn)
    .await?;
    let notes = rows
        .into_iter()
        .map(|(id, author_id, author, text, created_at, updated_at)| {
            let text = ClientNoteText::try_from(text).map_err(|_| {
                AppError::domain(
                    "CLIENT_NOTE_TEXT_CORRUPTED",
                    "Невалидный текст заметки в БД",
                )
            })?;
            Ok(ClientNoteSchema {
                id,
                text,
                author: PerformedBy {
                    id: author_id.0.into(),
                    name: author,
                },
                created_at: Instant(created_at.to_jiff()),
                updated_at: updated_at.map(|it| Instant(it.to_jiff())),
            })
        })
        .collect::<Result<_, AppError>>()?;
    Ok(ClientNotesListResponse { notes })
}

#[cfg(test)]
mod tests {
    use athletica_core::enums::{EndingSoonReason, TermPosition};
    use athletica_core::ids::BranchId;
    use athletica_core::money::Currency;
    use athletica_core::testing::TestDb;
    use athletica_core::values::CustomFieldKey;
    use jiff::civil::date;

    use super::*;

    /// «Сегодня» организации в сценариях списка.
    const TODAY: Date = date(2026, 11, 20);

    /// База теста, организация с филиалом контекста и вспомогательные вставки.
    struct Fixture {
        db: TestDb,
        ctx: EmployeeCtx,
        next_position: std::sync::atomic::AtomicI32,
    }

    impl Fixture {
        async fn new() -> Self {
            let db = TestDb::new().await.unwrap();
            let ctx = db.ctx().await.unwrap();
            sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'Основной')")
                .bind(ctx.branch_id)
                .bind(ctx.org_id)
                .execute(&db.pool)
                .await
                .unwrap();
            Self {
                db,
                ctx,
                next_position: Default::default(),
            }
        }

        async fn page(&self, query: &ClientListQuery) -> ClientListResponse {
            let mut conn = self.db.pool.acquire().await.unwrap();
            client_list(&self.ctx, &mut conn, query).await.unwrap()
        }

        async fn names(&self, query: &ClientListQuery) -> Vec<String> {
            self.page(query)
                .await
                .clients
                .into_iter()
                .map(|it| it.name)
                .collect()
        }

        async fn client_full(
            &self,
            name: &str,
            gender: &str,
            birthday: Option<Date>,
            archived: bool,
        ) -> ClientId {
            let id = ClientId::generate();
            sqlx::query(
                "INSERT INTO clients (id, org_id, name, gender, birthday, state)
                 VALUES ($1, $2, $3, $4::gender, $5, $6::client_state)",
            )
            .bind(id)
            .bind(self.ctx.org_id)
            .bind(name)
            .bind(gender)
            .bind(birthday.map(|it| it.to_sqlx()))
            .bind(if archived { "ARCHIVED" } else { "ACTIVE" })
            .execute(&self.db.pool)
            .await
            .unwrap();
            id
        }

        async fn client(&self, name: &str) -> ClientId {
            self.client_full(name, "MALE", None, false).await
        }

        async fn born(&self, name: &str, birthday: Date) -> ClientId {
            self.client_full(name, "MALE", Some(birthday), false).await
        }

        async fn group(&self, name: &str, branch_id: BranchId) -> GroupId {
            let id = GroupId::generate();
            sqlx::query("INSERT INTO groups (id, org_id, branch_id, name) VALUES ($1, $2, $3, $4)")
                .bind(id)
                .bind(self.ctx.org_id)
                .bind(branch_id)
                .bind(name)
                .execute(&self.db.pool)
                .await
                .unwrap();
            id
        }

        async fn enroll(&self, client_id: ClientId, group_id: GroupId) {
            sqlx::query("INSERT INTO enrollments (client_id, group_id) VALUES ($1, $2)")
                .bind(client_id)
                .bind(group_id)
                .execute(&self.db.pool)
                .await
                .unwrap();
        }

        async fn other_branch(&self) -> BranchId {
            let id = BranchId::generate();
            sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'Север')")
                .bind(id)
                .bind(self.ctx.org_id)
                .execute(&self.db.pool)
                .await
                .unwrap();
            id
        }

        /// Аванс клиента [client_id] на [minor] копеек — одна корректировка главной книги.
        async fn advance(&self, client_id: ClientId, minor: i64) {
            sqlx::query(
                "WITH adv AS (
                     INSERT INTO ledger_accounts (org_id, kind, client_id) VALUES ($1, 'advance', $2) RETURNING id),
                 adj AS (
                     INSERT INTO ledger_accounts (org_id, kind) VALUES ($1, 'adjustment')
                     ON CONFLICT ON CONSTRAINT uq_ledger_account_owner DO NOTHING RETURNING id),
                 adj_id AS (
                     SELECT id FROM adj UNION ALL
                     SELECT id FROM ledger_accounts WHERE org_id = $1 AND kind = 'adjustment'),
                 t AS (
                     INSERT INTO ledger_transactions (org_id, kind, occurred_on)
                     VALUES ($1, 'adjustment', DATE '2026-01-01') RETURNING id)
                 INSERT INTO ledger_postings (transaction_id, account_id, amount)
                 SELECT t.id, adv.id, -$3::numeric FROM t, adv
                 UNION ALL
                 SELECT t.id, (SELECT id FROM adj_id LIMIT 1), $3::numeric FROM t",
            )
            .bind(self.ctx.org_id)
            .bind(client_id)
            .bind(Decimal::new(minor, 2))
            .execute(&self.db.pool)
            .await
            .unwrap();
        }

        async fn contact(
            &self,
            client_id: ClientId,
            kind: &str,
            value: &str,
            label: Option<&str>,
            primary: bool,
        ) {
            let position = self
                .next_position
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            sqlx::query(
                "INSERT INTO client_contacts (id, org_id, client_id, type, value, label, is_primary, position)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
            )
            .bind(athletica_core::ids::ClientContactId::generate())
            .bind(self.ctx.org_id)
            .bind(client_id)
            .bind(kind)
            .bind(value)
            .bind(label)
            .bind(primary)
            .bind(position)
            .execute(&self.db.pool)
            .await
            .unwrap();
        }

        /// Абонемент [name] клиента [client_id] в состоянии [state]: действующий — со сроком [term] и остатком.
        async fn membership(
            &self,
            client_id: ClientId,
            name: &str,
            state: &str,
            term: Option<(Date, Date)>,
            sessions: (Option<i32>, Option<i32>),
            activation: (&str, Option<Date>),
        ) -> MembershipId {
            sqlx::query_scalar(
                "WITH s AS (
                     INSERT INTO sales (org_id, client_id, sold_on) VALUES ($1, $2, DATE '2026-11-01') RETURNING id),
                 i AS (
                     INSERT INTO sale_items (sale_id, kind, name, quantity, unit_price, amount)
                     SELECT id, 'membership', $3, 1, 0, 0 FROM s RETURNING id)
                 INSERT INTO memberships (org_id, client_id, name, state, activation_mode, activate_on,
                                          duration_value, duration_unit, close_mode, issued_on, sale_item_id,
                                          start_date, end_date, sessions_total, sessions_remaining,
                                          closed_on, close_reason)
                 SELECT $1, $2, $3, $4, $5, $6, 1, 'MONTH', 'MANUAL', DATE '2026-11-01', i.id, $7, $8, $9, $10,
                        CASE WHEN $4 = 'CLOSED' THEN $8 END, CASE WHEN $4 = 'CLOSED' THEN 'MANUAL' END
                 FROM i RETURNING id",
            )
            .bind(self.ctx.org_id)
            .bind(client_id)
            .bind(name)
            .bind(state)
            .bind(activation.0)
            .bind(activation.1.map(|it| it.to_sqlx()))
            .bind(term.map(|it| it.0.to_sqlx()))
            .bind(term.map(|it| it.1.to_sqlx()))
            .bind(sessions.0)
            .bind(sessions.1)
            .fetch_one(&self.db.pool)
            .await
            .unwrap()
        }

        async fn active(
            &self,
            client_id: ClientId,
            name: &str,
            term: (Date, Date),
            sessions: (Option<i32>, Option<i32>),
        ) -> MembershipId {
            self.membership(
                client_id,
                name,
                "ACTIVE",
                Some(term),
                sessions,
                ("IMMEDIATE", None),
            )
            .await
        }

        /// Занятие группы [group_id] в состоянии [status], на котором клиент [client_id] отмечен с [presence].
        async fn visit(
            &self,
            client_id: ClientId,
            group_id: GroupId,
            branch_id: BranchId,
            status: &str,
            presence: &str,
        ) -> SessionId {
            let hall: sqlx::types::Uuid = sqlx::query_scalar(
                "INSERT INTO halls (org_id, branch_id, name) VALUES ($1, $2, 'Зал ' || uuidv7()) RETURNING id",
            )
            .bind(self.ctx.org_id)
            .bind(branch_id)
            .fetch_one(&self.db.pool)
            .await
            .unwrap();
            let session = SessionId::generate();
            sqlx::query(
                "INSERT INTO sessions (id, org_id, group_id, date, start_time, end_time, hall_id, status)
                 VALUES ($1, $2, $3, DATE '2026-11-19', '10:00', '11:00', $4, $5::session_status)",
            )
            .bind(session)
            .bind(self.ctx.org_id)
            .bind(group_id)
            .bind(hall)
            .bind(status)
            .execute(&self.db.pool)
            .await
            .unwrap();
            sqlx::query(
                "INSERT INTO session_attendance (session_id, client_id, kind, presence)
                 VALUES ($1, $2, 'regular', $3::attendance_presence)",
            )
            .bind(session)
            .bind(client_id)
            .bind(presence)
            .execute(&self.db.pool)
            .await
            .unwrap();
            session
        }

        async fn debit(
            &self,
            client_id: ClientId,
            membership_id: MembershipId,
            session_id: SessionId,
            reversed: bool,
        ) {
            sqlx::query(
                "INSERT INTO membership_debits (org_id, membership_id, client_id, session_id, kind, reversed_at)
                 VALUES ($1, $2, $3, $4, 'REGULAR', CASE WHEN $5 THEN TIMESTAMPTZ '2026-11-19 12:00Z' END)",
            )
            .bind(self.ctx.org_id)
            .bind(membership_id)
            .bind(client_id)
            .bind(session_id)
            .bind(reversed)
            .execute(&self.db.pool)
            .await
            .unwrap();
        }
    }

    fn query() -> ClientListQuery {
        ClientListQuery::on(TODAY)
    }

    fn sorted(criteria: &[(ClientSortColumn, bool)]) -> ClientListQuery {
        ClientListQuery {
            sort: criteria
                .iter()
                .map(|&(column, ascending)| ClientSortCriterion { column, ascending })
                .collect(),
            ..query()
        }
    }

    fn range(from: Date, to: Date) -> Option<DateRange> {
        Some(DateRange { from, to })
    }

    #[tokio::test]
    async fn empty_org_isolation_and_total() {
        let f = Fixture::new().await;
        let empty = f.page(&query()).await;
        assert!(empty.clients.is_empty());
        assert_eq!(empty.total, 0);
        f.client("Анна").await;
        f.client("Борис").await;
        let other = f.db.ctx().await.unwrap();
        sqlx::query(
            "INSERT INTO clients (id, org_id, name, gender) VALUES ($1, $2, 'Чужой', 'MALE')",
        )
        .bind(ClientId::generate())
        .bind(other.org_id)
        .execute(&f.db.pool)
        .await
        .unwrap();
        let page = f.page(&query()).await;
        assert_eq!(page.total, 2);
        assert_eq!(f.names(&query()).await, ["Анна", "Борис"]);
        assert_eq!(page.clients[0].balance, Money::zero(Currency::Rub));
    }

    #[tokio::test]
    async fn filters_gender_archive_debt_and_groups() {
        let f = Fixture::new().await;
        let man = f.client_full("Муж", "MALE", None, false).await;
        let woman = f.client_full("Жен", "FEMALE", None, false).await;
        f.client_full("Архивный", "FEMALE", None, true).await;
        let free = f.client("Без группы").await;
        let group = f.group("Группа", f.ctx.branch_id).await;
        f.enroll(man, group).await;
        f.enroll(woman, group).await;
        f.advance(man, -300_000).await;
        f.advance(woman, 1_000_000).await;

        let by = |change: fn(&mut ClientListQuery)| {
            let mut q = query();
            change(&mut q);
            q
        };
        assert_eq!(
            f.names(&by(|q| q.gender = Some(Gender::Female))).await,
            ["Жен"]
        );
        let debtors = f.page(&by(|q| q.has_debt = true)).await;
        assert_eq!(debtors.clients.len(), 1);
        assert_eq!(debtors.clients[0].name, "Муж");
        assert_eq!(
            debtors.clients[0].balance,
            Money::new(-300_000, Currency::Rub)
        );
        assert_eq!(f.names(&by(|q| q.no_group = true)).await, ["Без группы"]);
        let mut in_group = query();
        in_group.group_id = Some(group);
        assert_eq!(f.names(&in_group).await, ["Жен", "Муж"]);
        let archived = f.page(&by(|q| q.archived = true)).await;
        assert_eq!(archived.clients.len(), 1);
        assert_eq!(archived.clients[0].name, "Архивный");
        assert_eq!(archived.clients[0].state, ClientState::Archived);
        assert!(
            f.page(&query())
                .await
                .clients
                .iter()
                .any(|it| it.id == free)
        );
    }

    #[tokio::test]
    async fn balance_name_and_birthday_sorts() {
        let f = Fixture::new().await;
        let a = f.born("A", date(1990, 1, 1)).await;
        let b = f.born("B", date(2000, 1, 1)).await;
        f.client("C").await;
        f.advance(a, 1_000).await;
        f.advance(b, 5_000).await;
        assert_eq!(
            f.names(&sorted(&[(ClientSortColumn::Balance, true)])).await,
            ["C", "A", "B"]
        );
        assert_eq!(
            f.names(&sorted(&[(ClientSortColumn::Balance, false)]))
                .await,
            ["B", "A", "C"]
        );
        assert_eq!(
            f.names(&sorted(&[(ClientSortColumn::Name, false)])).await,
            ["C", "B", "A"]
        );
        assert_eq!(
            f.names(&sorted(&[(ClientSortColumn::Birthday, true)]))
                .await,
            ["A", "B", "C"]
        );
        assert_eq!(
            f.names(&sorted(&[(ClientSortColumn::Birthday, false)]))
                .await,
            ["B", "A", "C"]
        );
    }

    #[tokio::test]
    async fn composite_sort_with_directions_and_nulls_last() {
        let f = Fixture::new().await;
        let anna = f.born("Анна", date(1990, 1, 1)).await;
        let boris = f.born("Борис", date(1990, 1, 1)).await;
        f.client("Виктор").await;
        f.client("Александр").await;
        f.advance(anna, 1_000).await;
        f.advance(boris, 1_000).await;
        let expected = ["Анна", "Борис", "Александр", "Виктор"];
        let by_balance = sorted(&[
            (ClientSortColumn::Balance, false),
            (ClientSortColumn::Name, true),
        ]);
        assert_eq!(f.names(&by_balance).await, expected);
        let by_birthday = sorted(&[
            (ClientSortColumn::Birthday, false),
            (ClientSortColumn::Name, true),
        ]);
        assert_eq!(f.names(&by_birthday).await, expected);
        let all = ClientListQuery {
            limit: None,
            ..query()
        };
        assert_eq!(
            f.names(&all).await,
            ["Александр", "Анна", "Борис", "Виктор"]
        );
    }

    #[tokio::test]
    async fn next_birthday_crosses_year_with_stable_order() {
        let f = Fixture::new().await;
        let today = f.born("Яна", date(2000, 12, 30)).await;
        let anna1 = f.born("Анна", date(2010, 12, 31)).await;
        let anna2 = f.born("Анна", date(1990, 12, 31)).await;
        let boris = f.born("Борис", date(1980, 12, 31)).await;
        let january = f.born("Александр", date(1970, 1, 1)).await;
        f.client("Без даты").await;
        let mut annas = [anna1, anna2];
        annas.sort_by_key(|it| it.to_string());
        let query = ClientListQuery {
            birthday: range(date(2026, 12, 30), date(2027, 1, 6)),
            limit: Some(2),
            ..sorted(&[
                (ClientSortColumn::NextBirthday, true),
                (ClientSortColumn::Name, true),
            ])
        };
        let first = f.page(&query).await;
        assert_eq!(
            first.clients.iter().map(|it| it.id).collect::<Vec<_>>(),
            [today, annas[0]]
        );
        assert_eq!(first.total, 5);
        let mut all = Vec::new();
        for offset in [0, 2, 4] {
            let page = f
                .page(&ClientListQuery {
                    offset,
                    ..query.clone()
                })
                .await;
            all.extend(page.clients.into_iter().map(|it| it.id));
        }
        assert_eq!(all, [today, annas[0], annas[1], boris, january]);
        let desc = ClientListQuery {
            limit: None,
            ..ClientListQuery {
                birthday: query.birthday,
                ..sorted(&[
                    (ClientSortColumn::NextBirthday, false),
                    (ClientSortColumn::Name, true),
                ])
            }
        };
        let ids: Vec<ClientId> = f
            .page(&desc)
            .await
            .clients
            .into_iter()
            .map(|it| it.id)
            .collect();
        assert_eq!(ids, [january, annas[0], annas[1], boris, today]);
    }

    #[tokio::test]
    async fn february_29_keeps_month_and_day() {
        let f = Fixture::new().await;
        f.born("Последний", date(1990, 3, 1)).await;
        f.born("Первый", date(1990, 2, 28)).await;
        f.born("Второй", date(2000, 2, 29)).await;
        let query = ClientListQuery {
            birthday: range(date(2028, 2, 28), date(2028, 3, 1)),
            ..sorted(&[(ClientSortColumn::NextBirthday, true)])
        };
        assert_eq!(f.names(&query).await, ["Первый", "Второй", "Последний"]);
        let march = ClientListQuery {
            birthday: range(date(2027, 3, 1), date(2027, 3, 1)),
            ..query
        };
        assert_eq!(f.names(&march).await, ["Последний"]);
    }

    #[tokio::test]
    async fn birthday_ranges_by_month_and_day() {
        let f = Fixture::new().await;
        f.born("Именинник", date(1990, 6, 19)).await;
        f.born("Конец недели", date(1990, 6, 25)).await;
        f.born("За пределами", date(1990, 6, 26)).await;
        f.born("31 декабря", date(1990, 12, 31)).await;
        f.born("3 января", date(1990, 1, 3)).await;
        f.client("Без ДР").await;
        let within = |from, to| ClientListQuery {
            birthday: range(from, to),
            ..query()
        };
        let day = f.page(&within(date(2026, 6, 19), date(2026, 6, 19))).await;
        assert_eq!(day.total, 1);
        assert_eq!(day.clients[0].name, "Именинник");
        assert_eq!(
            f.names(&within(date(2026, 6, 19), date(2026, 6, 25))).await,
            ["Именинник", "Конец недели"]
        );
        assert_eq!(
            f.names(&within(date(2026, 12, 29), date(2026, 1, 5))).await,
            ["3 января", "31 декабря"]
        );
        assert!(
            f.names(&within(date(2026, 7, 1), date(2026, 7, 1)))
                .await
                .is_empty()
        );
    }

    #[tokio::test]
    async fn pagination_offset_and_unlimited() {
        let f = Fixture::new().await;
        for name in ["A", "B", "C", "D", "E"] {
            f.client(name).await;
        }
        let page = |limit, offset| ClientListQuery {
            limit,
            offset,
            ..query()
        };
        let first = f.page(&page(Some(2), 0)).await;
        assert_eq!(first.total, 5);
        assert_eq!(f.names(&page(Some(2), 0)).await, ["A", "B"]);
        assert_eq!(f.names(&page(Some(2), 2)).await, ["C", "D"]);
        let beyond = f.page(&page(Some(10), 100)).await;
        assert!(beyond.clients.is_empty());
        assert_eq!(beyond.total, 5);
        assert_eq!(f.names(&page(None, 0)).await, ["A", "B", "C", "D", "E"]);
    }

    #[tokio::test]
    async fn search_by_name_and_phone_digits() {
        let f = Fixture::new().await;
        let petr = f.client_full("Пётр Иванов", "MALE", None, false).await;
        f.client_full("Иванна Женщина", "FEMALE", None, false).await;
        let anna = f.client_full("Анна Смирнова", "FEMALE", None, false).await;
        f.contact(petr, "PHONE", "8 (900) 123-45-67", None, true)
            .await;
        f.contact(anna, "EMAIL", "79001234567@example.com", None, true)
            .await;
        let search = |text: &str| ClientListQuery {
            search: Some(text.into()),
            ..query()
        };
        assert_eq!(
            f.names(&search("иван")).await,
            ["Иванна Женщина", "Пётр Иванов"]
        );
        assert_eq!(f.names(&search("+79001234567")).await, ["Пётр Иванов"]);
        assert_eq!(f.names(&search("123-45")).await, ["Пётр Иванов"]);
        let female = ClientListQuery {
            gender: Some(Gender::Female),
            ..search("иван")
        };
        assert_eq!(f.names(&female).await, ["Иванна Женщина"]);
    }

    #[tokio::test]
    async fn groups_contacts_and_custom_fields_per_client() {
        let f = Fixture::new().await;
        let a = f.client("A").await;
        f.client("B").await;
        f.enroll(a, f.group("Самбо", f.ctx.branch_id).await).await;
        let other = f.db.ctx().await.unwrap();
        sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'Чужой')")
            .bind(other.branch_id)
            .bind(other.org_id)
            .execute(&f.db.pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO groups (org_id, branch_id, name) VALUES ($1, $2, 'Чужая группа')")
            .bind(other.org_id)
            .bind(other.branch_id)
            .execute(&f.db.pool)
            .await
            .unwrap();
        f.contact(a, "PHONE", "+79991112233", Some("мама"), true)
            .await;
        f.contact(a, "PHONE", "+79994445566", Some("папа"), false)
            .await;
        let size = CustomFieldValue::Text {
            field_key: CustomFieldKey::try_from("size".to_owned()).unwrap(),
            value: "XL".into(),
        };
        sqlx::query("UPDATE clients SET custom_fields = $1 WHERE id = $2")
            .bind(Json(vec![size.clone()]))
            .bind(a)
            .execute(&f.db.pool)
            .await
            .unwrap();

        let page = f.page(&query()).await;
        let (item_a, item_b) = (&page.clients[0], &page.clients[1]);
        assert_eq!(
            item_a
                .groups
                .iter()
                .map(|it| it.name.as_str())
                .collect::<Vec<_>>(),
            ["Самбо"]
        );
        assert_eq!(
            item_a
                .contacts
                .iter()
                .map(|it| (it.value.as_str(), it.label.as_deref(), it.is_primary))
                .collect::<Vec<_>>(),
            [
                ("+79991112233", Some("мама"), true),
                ("+79994445566", Some("папа"), false)
            ]
        );
        assert_eq!(item_a.custom_fields, [size]);
        assert!(
            item_b.groups.is_empty()
                && item_b.contacts.is_empty()
                && item_b.custom_fields.is_empty()
        );
    }

    fn active_state(membership: &ClientListMembership) -> &ClientListMembershipStateActive {
        match &membership.state {
            ClientListMembershipState::Active(state) => state,
            ClientListMembershipState::Inactive(_) => {
                panic!("ожидался действующий: {membership:?}")
            }
        }
    }

    #[tokio::test]
    async fn memberships_order_and_states() {
        let f = Fixture::new().await;
        let anna = f.client("Анна").await;
        assert!(f.page(&query()).await.clients[0].memberships.is_empty());
        f.membership(
            anna,
            "Следующий",
            "INACTIVE",
            None,
            (Some(8), Some(8)),
            ("ON_FIRST_VISIT", None),
        )
        .await;
        f.active(
            anna,
            "Истёкший",
            (date(2026, 10, 15), date(2026, 11, 15)),
            (Some(8), Some(2)),
        )
        .await;
        f.active(
            anna,
            "Юниор",
            (date(2026, 11, 1), date(2026, 12, 31)),
            (None, None),
        )
        .await;
        f.active(
            anna,
            "Мини 8",
            (date(2026, 11, 3), date(2026, 12, 3)),
            (Some(12), Some(8)),
        )
        .await;
        f.active(
            anna,
            "Скоро",
            (date(2026, 10, 23), date(2026, 11, 22)),
            (Some(8), Some(1)),
        )
        .await;
        f.active(
            anna,
            "Не начался",
            (date(2026, 12, 1), date(2026, 12, 31)),
            (Some(8), Some(8)),
        )
        .await;
        let closed = f
            .active(
                anna,
                "Старый",
                (date(2026, 9, 1), date(2026, 9, 30)),
                (Some(8), Some(8)),
            )
            .await;
        sqlx::query("UPDATE memberships SET state = 'CLOSED', closed_on = end_date, close_reason = 'MANUAL' WHERE id = $1")
            .bind(closed)
            .execute(&f.db.pool)
            .await
            .unwrap();
        f.membership(
            anna,
            "Отозванный",
            "REVOKED",
            Some((date(2026, 11, 1), date(2026, 11, 30))),
            (Some(8), Some(8)),
            ("IMMEDIATE", None),
        )
        .await;

        let memberships = f.page(&query()).await.clients.remove(0).memberships;
        assert_eq!(
            memberships
                .iter()
                .map(|it| it.name.as_str())
                .collect::<Vec<_>>(),
            [
                "Скоро",
                "Мини 8",
                "Юниор",
                "Не начался",
                "Истёкший",
                "Следующий"
            ]
        );
        let soon = active_state(&memberships[0]);
        assert_eq!(
            soon.ending_soon,
            [EndingSoonReason::ByDate, EndingSoonReason::BySessions]
        );
        let mini = active_state(&memberships[1]);
        assert_eq!(
            (
                memberships[1].sessions_total,
                memberships[1].sessions_remaining
            ),
            (Some(12), Some(8))
        );
        assert_eq!(mini.term_position, TermPosition::InTerm);
        assert_eq!(mini.end_date, LocalDate(date(2026, 12, 3)));
        assert!(mini.ending_soon.is_empty() && !mini.close_pending);
        assert_eq!(memberships[2].sessions_total, None);
        let not_started = active_state(&memberships[3]);
        assert_eq!(not_started.term_position, TermPosition::NotStarted);
        assert!(not_started.ending_soon.is_empty() && !not_started.close_pending);
        let expired = active_state(&memberships[4]);
        assert_eq!(expired.term_position, TermPosition::Expired);
        assert!(expired.close_pending);
        match &memberships[5].state {
            ClientListMembershipState::Inactive(state) => {
                assert_eq!(state.activation_mode, ActivationMode::OnFirstVisit);
                assert_eq!(state.activate_on, None);
            }
            ClientListMembershipState::Active(_) => panic!("ожидался неактивированный"),
        }
    }

    #[tokio::test]
    async fn ending_soon_by_date_and_sessions_and_activation_on_date() {
        let f = Fixture::new().await;
        let anna = f.client("Анна").await;
        f.active(
            anna,
            "Мини 8",
            (date(2026, 11, 1), date(2026, 11, 25)),
            (Some(8), Some(1)),
        )
        .await;
        f.membership(
            anna,
            "С даты",
            "INACTIVE",
            None,
            (Some(8), Some(8)),
            ("ON_DATE", Some(date(2026, 12, 1))),
        )
        .await;
        let memberships = f.page(&query()).await.clients.remove(0).memberships;
        assert_eq!(
            active_state(&memberships[0]).ending_soon,
            [EndingSoonReason::ByDate, EndingSoonReason::BySessions]
        );
        match &memberships[1].state {
            ClientListMembershipState::Inactive(state) => {
                assert_eq!(state.activation_mode, ActivationMode::OnDate);
                assert_eq!(state.activate_on, Some(LocalDate(date(2026, 12, 1))));
            }
            ClientListMembershipState::Active(_) => panic!("ожидался неактивированный"),
        }
    }

    #[tokio::test]
    async fn unpaid_sessions_by_branch_presence_status_and_debits() {
        let f = Fixture::new().await;
        let anna = f.client("Анна").await;
        assert_eq!(f.page(&query()).await.clients[0].unpaid_sessions, 0);
        let branch = f.ctx.branch_id;
        let mini = f.group("Мини", branch).await;
        let junior = f.group("Юниор", branch).await;
        f.enroll(anna, mini).await;
        f.visit(anna, mini, branch, "completed", "present").await;
        f.visit(anna, junior, branch, "completed", "present").await;
        f.visit(anna, mini, branch, "completed", "absent").await;
        f.visit(anna, mini, branch, "scheduled", "present").await;
        let north = f.other_branch().await;
        f.visit(
            anna,
            f.group("Север", north).await,
            north,
            "completed",
            "present",
        )
        .await;
        let membership = f
            .active(
                anna,
                "Мини 8",
                (date(2026, 11, 1), date(2026, 12, 1)),
                (Some(8), Some(8)),
            )
            .await;
        let reversed = f.visit(anna, mini, branch, "completed", "present").await;
        f.debit(anna, membership, reversed, true).await;
        let paid = f.visit(anna, mini, branch, "completed", "present").await;
        f.debit(anna, membership, paid, false).await;
        assert_eq!(f.page(&query()).await.clients[0].unpaid_sessions, 3);

        let export = ClientListQuery {
            with_memberships: false,
            limit: None,
            ..query()
        };
        let item = f.page(&export).await.clients.remove(0);
        assert!(item.memberships.is_empty());
        assert_eq!(item.unpaid_sessions, 0);
    }

    #[tokio::test]
    async fn memberships_follow_pagination() {
        let f = Fixture::new().await;
        let mut ids = Vec::new();
        for index in 1..=120 {
            ids.push(f.client(&format!("Клиент {index:03}")).await);
        }
        let group = f.group("Мини", f.ctx.branch_id).await;
        for id in [ids[0], ids[119]] {
            f.active(
                id,
                "Мини 8",
                (date(2026, 11, 1), date(2026, 12, 1)),
                (Some(8), Some(8)),
            )
            .await;
            f.visit(id, group, f.ctx.branch_id, "completed", "present")
                .await;
        }
        let first = f
            .page(&ClientListQuery {
                limit: Some(50),
                ..query()
            })
            .await;
        let last = f
            .page(&ClientListQuery {
                limit: Some(50),
                offset: 100,
                ..query()
            })
            .await;
        assert_eq!((first.total, last.total), (120, 120));
        assert_eq!((first.clients.len(), last.clients.len()), (50, 20));
        for item in [&first.clients[0], &last.clients[19]] {
            assert_eq!(
                item.memberships
                    .iter()
                    .map(|it| it.name.as_str())
                    .collect::<Vec<_>>(),
                ["Мини 8"]
            );
            assert_eq!(item.unpaid_sessions, 1);
        }
        assert!(
            first.clients[1..]
                .iter()
                .all(|it| it.memberships.is_empty() && it.unpaid_sessions == 0)
        );
    }

    /// Справки до 28.11, 29.11, 12.12, 13.12, без справки и только на проверке; «сегодня» — 29.11.
    async fn certificates(enabled: bool) -> Fixture {
        let f = Fixture::new().await;
        sqlx::query("INSERT INTO medical_certificate_settings (org_id, enabled) VALUES ($1, $2)")
            .bind(f.ctx.org_id)
            .bind(enabled)
            .execute(&f.db.pool)
            .await
            .unwrap();
        let upload = UploadId::generate();
        sqlx::query(
            "INSERT INTO uploads (id, org_id, uploaded_by, object_key, original_name, content_type, size_bytes)
             VALUES ($1, $2, $3, 'k', 'справка.pdf', 'application/pdf', 1)",
        )
        .bind(upload)
        .bind(f.ctx.org_id)
        .bind(f.ctx.user_id)
        .execute(&f.db.pool)
        .await
        .unwrap();
        let rows = [
            ("a-28.11", Some(date(2026, 11, 28)), None),
            ("b-29.11", Some(date(2026, 11, 29)), None),
            ("c-12.12", Some(date(2026, 12, 12)), None),
            ("d-13.12", Some(date(2026, 12, 13)), None),
            ("e-нет", None, None),
            ("f-проверка", None, Some(upload)),
        ];
        for (name, until, pending) in rows {
            let id = f.client(name).await;
            if until.is_some() || pending.is_some() {
                sqlx::query(
                    "INSERT INTO client_medical_certificates (client_id, org_id, valid_until, pending_upload_id)
                     VALUES ($1, $2, $3, $4)",
                )
                .bind(id)
                .bind(f.ctx.org_id)
                .bind(until.map(|it: Date| it.to_sqlx()))
                .bind(pending)
                .execute(&f.db.pool)
                .await
                .unwrap();
            }
        }
        f
    }

    fn certificate_query(
        filter: Option<MedicalCertificateFilter>,
        sort: Option<(ClientSortColumn, bool)>,
    ) -> ClientListQuery {
        let criteria: Vec<_> = sort
            .into_iter()
            .chain([(ClientSortColumn::Name, true)])
            .collect();
        ClientListQuery {
            today: date(2026, 11, 29),
            medical_certificate: filter,
            ..sorted(&criteria)
        }
    }

    #[tokio::test]
    async fn certificate_filters_match_row_state_boundaries() {
        let f = certificates(true).await;
        let cases = [
            (
                MedicalCertificateFilter::Expiring,
                vec!["b-29.11", "c-12.12"],
            ),
            (MedicalCertificateFilter::Expired, vec!["a-28.11"]),
            (
                MedicalCertificateFilter::Missing,
                vec!["e-нет", "f-проверка"],
            ),
            (MedicalCertificateFilter::Pending, vec!["f-проверка"]),
        ];
        for (filter, expected) in cases {
            let names = f.names(&certificate_query(Some(filter), None)).await;
            assert_eq!(names, expected, "{filter:?}");
        }

        let rows = f.page(&certificate_query(None, None)).await.clients;
        let valid = |day, expiring_soon| {
            Some(MedicalCertificateStateSchema::Valid(
                MedicalCertificateStateSchemaValid {
                    until: LocalDate(day),
                    expiring_soon,
                },
            ))
        };
        assert_eq!(
            rows[0].medical_certificate,
            Some(MedicalCertificateStateSchema::Expired(
                MedicalCertificateStateSchemaExpired {
                    until: LocalDate(date(2026, 11, 28))
                }
            ))
        );
        assert_eq!(rows[1].medical_certificate, valid(date(2026, 11, 29), true));
        assert_eq!(rows[2].medical_certificate, valid(date(2026, 12, 12), true));
        assert_eq!(
            rows[3].medical_certificate,
            valid(date(2026, 12, 13), false)
        );
        assert_eq!(
            rows[4].medical_certificate,
            Some(MedicalCertificateStateSchema::Missing(
                MedicalCertificateStateSchemaMissing {}
            ))
        );
        assert!(rows[5].medical_certificate_pending && !rows[4].medical_certificate_pending);
    }

    #[tokio::test]
    async fn certificate_sort_puts_missing_last_both_ways() {
        let f = certificates(true).await;
        let asc = certificate_query(None, Some((ClientSortColumn::MedicalCertificate, true)));
        assert_eq!(
            f.names(&asc).await,
            [
                "a-28.11",
                "b-29.11",
                "c-12.12",
                "d-13.12",
                "e-нет",
                "f-проверка"
            ]
        );
        let desc = certificate_query(None, Some((ClientSortColumn::MedicalCertificate, false)));
        assert_eq!(
            f.names(&desc).await,
            [
                "d-13.12",
                "c-12.12",
                "b-29.11",
                "a-28.11",
                "e-нет",
                "f-проверка"
            ]
        );
    }

    #[tokio::test]
    async fn disabled_certificates_hide_state_and_ignore_filter() {
        let f = certificates(false).await;
        let expired = certificate_query(Some(MedicalCertificateFilter::Expired), None);
        assert_eq!(f.names(&expired).await.len(), 6);
        f.page(&certificate_query(None, None))
            .await
            .clients
            .iter()
            .for_each(|it| {
                assert_eq!(it.medical_certificate, None);
                assert!(!it.medical_certificate_pending);
            });
    }

    #[tokio::test]
    async fn client_notes_with_author_names() {
        let f = Fixture::new().await;
        f.db.insert_employee(&f.ctx).await.unwrap();
        let anna = f.client("Анна").await;
        for (text, at) in [
            ("первая", "2026-11-01 10:00Z"),
            ("вторая", "2026-11-02 10:00Z"),
        ] {
            sqlx::query(
                "INSERT INTO client_notes (org_id, client_id, author_id, text, created_at)
                 VALUES ($1, $2, $3, $4, $5::timestamptz)",
            )
            .bind(f.ctx.org_id)
            .bind(anna)
            .bind(f.ctx.employee.id)
            .bind(text)
            .bind(at)
            .execute(&f.db.pool)
            .await
            .unwrap();
        }
        let mut conn = f.db.pool.acquire().await.unwrap();
        let notes = client_notes(&f.ctx, &mut conn, anna).await.unwrap().notes;
        assert_eq!(
            notes
                .iter()
                .map(|it| (it.text.as_str(), it.author.name.as_str()))
                .collect::<Vec<_>>(),
            [("вторая", "Сотрудник"), ("первая", "Сотрудник")]
        );
    }
}
