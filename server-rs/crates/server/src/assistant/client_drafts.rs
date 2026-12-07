//! Карточка одного нового клиента: подготовка без записи и атомарная доменная запись после подтверждения —
//! аналог `assistant/tools/ClientDrafts.kt`.

use api::generated::models::{
    AssistantBlockClientCreated, AssistantBlockClientDraft, AssistantClientPayload,
    AssistantDraftStatus, ClientContactInput,
};
use athletica_core::auth::EmployeeCtx;
use athletica_core::customfields::{CustomFieldDefinition, CustomFieldValue, values_for_creation};
use athletica_core::enums::{ContactType, Gender};
use athletica_core::errors::AppError;
use athletica_core::ids::{ClientContactId, ClientId, RawUuid};
use athletica_core::time::LocalDate;
use athletica_core::values::{NonBlankName, kotlin_trim};
use domain::client_contacts::{self, ClientContact, PhoneDigits, normalized};
use domain::clients::{ActiveClient, CLIENT_CUSTOM_FIELD_ENTITY_TYPE, ClientFields};
use domain::custom_fields;
use indexmap::IndexMap;
use serde::Deserialize;
use sqlx::PgConnection;

use super::assistant_error;
use super::storage::{AssistantStorage, from_json, to_json};

/// Аргументы `prepare_client` до проверки доменными типами.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrepareClientArgs {
    /// ФИО.
    #[serde(default)]
    pub name: Option<String>,
    /// Пол.
    #[serde(default)]
    pub gender: Option<Gender>,
    /// Дата рождения `YYYY-MM-DD`.
    #[serde(default)]
    pub birthday: Option<String>,
    /// Контакты.
    #[serde(default)]
    pub contacts: Vec<ClientContactInput>,
    /// Значения доп. полей строками по ключу поля.
    #[serde(default)]
    pub custom_fields: IndexMap<String, String>,
}

/// Проверяет данные [args] хода [message] диалога [dialog] и показывает карточку, не создавая доменных записей;
/// карточка заменяет прежнюю ожидающую.
pub async fn prepare(
    storage: AssistantStorage<'_>,
    tx: &mut PgConnection,
    dialog: RawUuid,
    message: RawUuid,
    args: PrepareClientArgs,
) -> Result<AssistantBlockClientDraft, AppError> {
    let ctx = storage.ctx;
    storage.require_processing(tx, dialog, message).await?;
    let name = NonBlankName::try_from(args.name.unwrap_or_default())?;
    let gender = args
        .gender
        .ok_or_else(|| assistant_error("GENDER_REQUIRED"))?;
    let fields = custom_fields::all(ctx, tx, CLIENT_CUSTOM_FIELD_ENTITY_TYPE).await?;
    let known = |key: &str| {
        fields
            .iter()
            .any(|it| it.common().field_key.as_str() == key)
    };
    if args.custom_fields.keys().any(|key| !known(key)) {
        return Err(assistant_error("VALIDATION"));
    }
    let mut values = Vec::new();
    for field in &fields {
        let Some(raw) = args.custom_fields.get(field.common().field_key.as_str()) else {
            continue;
        };
        let field_key = field.common().field_key.clone();
        values.push(match field {
            CustomFieldDefinition::Number { .. } => CustomFieldValue::Number {
                field_key,
                // пробелы по краям — как `toDoubleOrNull`; NaN и бесконечность JSON карточки не хранит
                value: raw
                    .trim_matches(|c: char| c <= ' ')
                    .parse::<f64>()
                    .ok()
                    .filter(|it| it.is_finite())
                    .ok_or_else(|| assistant_error("VALIDATION"))?,
            },
            CustomFieldDefinition::Bool { .. } => CustomFieldValue::Bool {
                field_key,
                value: match raw.as_str() {
                    "true" => true,
                    "false" => false,
                    _ => return Err(assistant_error("VALIDATION")),
                },
            },
            CustomFieldDefinition::Date { .. } => CustomFieldValue::Date {
                field_key,
                value: date(raw)?.0,
            },
            CustomFieldDefinition::Select { .. } => CustomFieldValue::Select {
                field_key,
                value: raw.clone(),
            },
            _ => CustomFieldValue::Text {
                field_key,
                value: raw.clone(),
            },
        });
    }
    if let Some(missing) = fields.iter().find(|field| {
        field.common().is_required
            && args
                .custom_fields
                .get(field.common().field_key.as_str())
                .is_none_or(|raw| kotlin_trim(raw).is_empty())
    }) {
        let common = missing.common();
        return Err(AppError::domain(
            "ASSISTANT_FIELD_REQUIRED",
            format!("{} ({})", common.label, common.field_key.as_str()),
        ));
    }
    let id = ClientId::generate();
    let birthday = args.birthday.as_deref().map(date).transpose()?;
    let payload = AssistantClientPayload {
        name: name.as_str().to_owned(),
        gender,
        birthday,
        contacts: validate_contacts(&args.contacts)?,
        custom_fields: values_for_creation(&fields, values)?,
        custom_field_labels: fields
            .iter()
            .map(|it| {
                (
                    it.common().field_key.as_str().to_owned(),
                    it.common().label.clone(),
                )
            })
            .collect(),
    };
    storage.supersede_pending(tx, dialog).await?;
    sqlx::query(
        "INSERT INTO assistant_client_drafts(client_id, dialog_id, org_id, message_id, payload, status)
         VALUES ($1, $2, $3, $4, $5::jsonb, 'pending')",
    )
    .bind(id)
    .bind(dialog)
    .bind(ctx.org_id)
    .bind(message)
    .bind(to_json(&payload)?)
    .execute(&mut *tx)
    .await?;
    Ok(AssistantBlockClientDraft {
        client_id: id,
        payload,
        status: AssistantDraftStatus::Pending,
    })
}

/// Диалог карточки [client] — только у её владельца, без раскрытия чужих ID (`ASSISTANT_DIALOG_UNAVAILABLE`).
pub async fn dialog_of(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    client: ClientId,
) -> Result<RawUuid, AppError> {
    let id: Option<RawUuid> = sqlx::query_scalar(
        "SELECT d.id FROM assistant_client_drafts c
         JOIN assistant_dialogs d ON d.id = c.dialog_id AND d.org_id = c.org_id
         WHERE c.client_id = $1 AND d.org_id = $2 AND d.employee_id = $3",
    )
    .bind(client)
    .bind(ctx.org_id)
    .bind(ctx.employee.id)
    .fetch_optional(tx)
    .await?;
    id.ok_or_else(|| assistant_error("DIALOG_UNAVAILABLE"))
}

/// Создаёт клиента карточки [client] диалога [dialog] в транзакции вызывающего кода; повтор возвращает ту же
/// квитанцию. Прямое подтверждение без [current] (хода инструмента) отклоняется, пока в диалоге идёт ход: он
/// может заменить карточку.
pub async fn save(
    storage: AssistantStorage<'_>,
    tx: &mut PgConnection,
    dialog: RawUuid,
    client: ClientId,
    current: Option<RawUuid>,
) -> Result<AssistantBlockClientCreated, AppError> {
    let ctx = storage.ctx;
    storage.lock_dialog(tx, dialog).await?;
    if let Some(current) = current {
        storage.require_processing(tx, dialog, current).await?;
    }
    let draft: Option<(String, String, RawUuid)> = sqlx::query_as(
        "SELECT status, payload::text, message_id FROM assistant_client_drafts
         WHERE client_id = $1 AND dialog_id = $2 AND org_id = $3 FOR UPDATE",
    )
    .bind(client)
    .bind(dialog)
    .bind(ctx.org_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (status, payload, card) = draft.ok_or_else(|| assistant_error("DIALOG_UNAVAILABLE"))?;
    if status == "executed" {
        return Ok(AssistantBlockClientCreated { client_id: client });
    }
    if status != "pending" {
        return Err(assistant_error("DRAFT_SUPERSEDED"));
    }
    storage
        .require_confirmable(tx, dialog, card, current)
        .await?;
    let payload: AssistantClientPayload = from_json(&payload)?;
    create_client(storage, tx, client, payload).await?;
    sqlx::query(
        "UPDATE assistant_client_drafts SET status = 'executed' WHERE client_id = $1 AND dialog_id = $2 AND org_id = $3",
    )
    .bind(client)
    .bind(dialog)
    .bind(ctx.org_id)
    .execute(tx)
    .await?;
    Ok(AssistantBlockClientCreated { client_id: client })
}

/// Создаёт клиента [id] по данным карточки [payload] с повторной проверкой контактов — общая запись карточки и
/// импорта.
pub async fn create_client(
    storage: AssistantStorage<'_>,
    tx: &mut PgConnection,
    id: ClientId,
    payload: AssistantClientPayload,
) -> Result<(), AppError> {
    let contacts = validate_contacts(&payload.contacts)?;
    let fields = ClientFields {
        name: NonBlankName::try_from(payload.name)?,
        avatar_id: None,
        birthday: payload.birthday.map(|it| it.0),
        gender: payload.gender,
        lead_source_id: None,
        custom_fields: payload.custom_fields,
    };
    let created = ActiveClient::create(storage.ctx, tx, id, fields).await?;
    let contacts = contacts
        .into_iter()
        .map(|it| ClientContact {
            id: ClientContactId::generate(),
            kind: it.r#type,
            value: it.value,
            label: it.label,
            is_primary: it.is_primary,
        })
        .collect();
    client_contacts::replace(storage.ctx, tx, &created, contacts, storage.now).await
}

/// Календарная дата `YYYY-MM-DD` из аргументов модели; иначе — `ASSISTANT_VALIDATION`.
fn date(raw: &str) -> Result<LocalDate, AppError> {
    raw.parse().map_err(|_| assistant_error("VALIDATION"))
}

/// Допустимое значение контакта — правило, общее для карточки клиента и импорта: телефон — цифры и `+()- .`,
/// от 7 до 15 цифр; почта — `x@y.z`; прочее — непустое; не длиннее 512 символов.
pub fn is_valid_contact(kind: ContactType, raw: &str) -> bool {
    let value = kotlin_trim(raw);
    let valid = match kind {
        ContactType::Phone => {
            value
                .chars()
                .all(|c| c.is_numeric() || "+()- .".contains(c))
                && PhoneDigits::from(value).is_some_and(|it| (7..=15).contains(&it.as_str().len()))
        }
        ContactType::Email => is_email(value),
        _ => !value.is_empty(),
    };
    valid && value.encode_utf16().count() <= 512
}

/// Адрес вида `[^\s@]+@[^\s@]+\.[^\s@]+` целиком; `\s` — пробельные символы ASCII, как в регулярных выражениях
/// Java.
fn is_email(value: &str) -> bool {
    let space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r');
    let plain = |part: &str| !part.is_empty() && !part.chars().any(|c| c == '@' || space(c));
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };
    plain(local)
        && !domain.contains('@')
        && !domain.chars().any(space)
        && domain
            .char_indices()
            .any(|(at, c)| c == '.' && plain(&domain[..at]) && plain(&domain[at + 1..]))
}

/// Проверяет контакты [values] до карточки и повторно перед сохранением и приводит их к хранимому виду
/// ([`normalized`]): карточка показывает ровно то, что будет записано. Негодный — `ASSISTANT_VALIDATION`.
pub fn validate_contacts(
    values: &[ClientContactInput],
) -> Result<Vec<ClientContactInput>, AppError> {
    let contacts = values
        .iter()
        .map(|contact| {
            if !is_valid_contact(contact.r#type, &contact.value) {
                return Err(assistant_error("VALIDATION"));
            }
            Ok(ClientContact {
                id: ClientContactId::generate(),
                kind: contact.r#type,
                value: kotlin_trim(&contact.value).to_owned(),
                label: contact.label.clone(),
                is_primary: contact.is_primary,
            })
        })
        .collect::<Result<Vec<_>, AppError>>()?;
    Ok(normalized(contacts)?
        .into_iter()
        .map(|it| ClientContactInput {
            r#type: it.kind,
            value: it.value,
            label: it.label,
            is_primary: it.is_primary,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contact_rules_match_kotlin() {
        assert!(is_valid_contact(ContactType::Phone, " +7 (909) 130-22-11 "));
        assert!(!is_valid_contact(ContactType::Phone, "123456"));
        assert!(!is_valid_contact(ContactType::Phone, "8909130221a"));
        assert!(!is_valid_contact(ContactType::Phone, "1234567890123456"));
        assert!(is_valid_contact(ContactType::Email, "a.b@c.d.ru"));
        for bad in ["a@b", "a@@b.c", "a b@c.d", "@c.d", "a@.d", "a@c."] {
            assert!(!is_valid_contact(ContactType::Email, bad), "{bad}");
        }
        assert!(is_valid_contact(ContactType::Email, "a@b..c"));
        assert!(!is_valid_contact(ContactType::Telegram, "  "));
        assert!(!is_valid_contact(ContactType::Telegram, &"я".repeat(513)));
    }

    #[test]
    fn contacts_are_normalized_for_the_card() {
        let input = |value: &str, primary: bool| ClientContactInput {
            r#type: ContactType::Phone,
            value: value.into(),
            label: Some(" мама ".into()),
            is_primary: primary,
        };
        let contacts =
            validate_contacts(&[input(" 89091302211 ", false), input("89091302212", true)])
                .unwrap();
        let view: Vec<_> = contacts
            .iter()
            .map(|it| (it.value.as_str(), it.label.as_deref(), it.is_primary))
            .collect();
        assert_eq!(
            view,
            [
                ("89091302212", Some("мама"), true),
                ("89091302211", Some("мама"), false)
            ]
        );
        assert_eq!(
            validate_contacts(&[input("x", false)]).unwrap_err().code(),
            "ASSISTANT_VALIDATION"
        );
    }
}
