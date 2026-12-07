//! Контакты клиентов — аналог `domain/clientcontacts` (`ClientContact`, `normalized`, `DbClientContacts`).

use athletica_core::auth::{Actor, EmployeeCtx};
use athletica_core::enums::ContactType;
use athletica_core::errors::AppError;
use athletica_core::ids::{ClientContactId, ClientId};
use athletica_core::values::kotlin_trim;
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;

use crate::clients::ActiveClient;

/// Контакт клиента: значение [`ClientContact::value`] типа [`ClientContact::kind`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientContact {
    /// Идентификатор контакта.
    pub id: ClientContactId,
    /// Тип контакта.
    pub kind: ContactType,
    /// Значение: номер, адрес, имя пользователя.
    pub value: String,
    /// Свободный комментарий, например «мама»; `None` — без комментария.
    pub label: Option<String>,
    /// Основной контакт своего типа.
    pub is_primary: bool,
}

/// Наибольшая длина комментария к контакту после обрезки пробелов.
pub const MAX_CONTACT_LABEL_LENGTH: usize = 100;

/// Набор контактов [contacts] в том виде, в котором он хранится: комментарии без пробелов по краям (пустой —
/// `None`), ровно один основной в каждом типе (не отмечен — первый контакт типа), контакты одного типа подряд
/// в порядке появления типа, основной — первым в типе. Два основных в одном типе — `CONTACT_PRIMARY_DUPLICATE`,
/// комментарий длиннее [`MAX_CONTACT_LABEL_LENGTH`] — `CONTACT_LABEL_TOO_LONG`.
pub fn normalized(contacts: Vec<ClientContact>) -> Result<Vec<ClientContact>, AppError> {
    let mut kinds: Vec<ContactType> = Vec::new();
    contacts.iter().for_each(|it| {
        if !kinds.contains(&it.kind) {
            kinds.push(it.kind);
        }
    });
    let mut stored = Vec::with_capacity(contacts.len());
    for kind in kinds {
        let same: Vec<&ClientContact> = contacts.iter().filter(|it| it.kind == kind).collect();
        athletica_core::ensure!(
            same.iter().filter(|it| it.is_primary).count() <= 1,
            "CONTACT_PRIMARY_DUPLICATE",
            "У клиента может быть только один основной контакт каждого типа"
        );
        let primary = same.iter().position(|it| it.is_primary).unwrap_or(0);
        let ordered = std::iter::once(primary).chain((0..same.len()).filter(|it| *it != primary));
        for index in ordered {
            let contact = same[index];
            let label = contact
                .label
                .as_deref()
                .map(kotlin_trim)
                .filter(|it| !it.is_empty());
            athletica_core::ensure!(
                label.is_none_or(|it| it.encode_utf16().count() <= MAX_CONTACT_LABEL_LENGTH),
                "CONTACT_LABEL_TOO_LONG",
                format!("Комментарий к контакту длиннее {MAX_CONTACT_LABEL_LENGTH} символов")
            );
            stored.push(ClientContact {
                label: label.map(str::to_owned),
                is_primary: index == primary,
                ..contact.clone()
            });
        }
    }
    Ok(stored)
}

/// Контакты клиента [client_id] организации [ctx] в порядке хранения.
pub async fn by_client(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    client_id: ClientId,
) -> Result<Vec<ClientContact>, AppError> {
    let rows: Vec<(ClientContactId, String, String, Option<String>, bool)> = sqlx::query_as(
        "SELECT id, type, value, label, is_primary
         FROM client_contacts
         WHERE client_id = $1 AND org_id = $2
         ORDER BY position",
    )
    .bind(client_id)
    .bind(ctx.org_id)
    .fetch_all(tx)
    .await?;
    rows.into_iter()
        .map(|(id, kind, value, label, is_primary)| {
            Ok(ClientContact {
                id,
                kind: contact_type(&kind)?,
                value,
                label,
                is_primary,
            })
        })
        .collect()
}

/// Полностью заменяет контакты клиента [client] организации [ctx] на [contacts], приведённые к [`normalized`].
/// В той же транзакции отключает (момент [now]) доступы к кабинету клиента по удалённым номерам: иначе прежний
/// владелец номера продолжал бы видеть данные клиента. Клиент ушёл в архив — `CLIENT_ARCHIVED`.
pub async fn replace(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    client: &ActiveClient,
    contacts: Vec<ClientContact>,
    now: Timestamp,
) -> Result<(), AppError> {
    client.lock_for_write(ctx, tx).await?;
    let stored = normalized(contacts)?;
    let client_id = client.data().id;
    sqlx::query("DELETE FROM client_contacts WHERE client_id = $1 AND org_id = $2")
        .bind(client_id)
        .bind(ctx.org_id)
        .execute(&mut *tx)
        .await?;
    for (position, contact) in stored.iter().enumerate() {
        sqlx::query(
            "INSERT INTO client_contacts (id, org_id, client_id, type, value, label, is_primary, position)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(contact.id)
        .bind(ctx.org_id)
        .bind(client_id)
        .bind(contact_type_name(contact.kind))
        .bind(&contact.value)
        .bind(&contact.label)
        .bind(contact.is_primary)
        .bind(i32::try_from(position).unwrap_or(i32::MAX))
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query(
        "UPDATE client_app_access
         SET status = 'DISABLED', status_changed_at = $1
         WHERE org_id = $2 AND client_id = $3 AND status <> 'DISABLED'
           AND phone_digits NOT IN (
               SELECT normalized_phone(value)
               FROM client_contacts
               WHERE org_id = $2 AND client_id = $3 AND type = 'PHONE'
           )",
    )
    .bind(now.to_sqlx())
    .bind(ctx.org_id)
    .bind(client_id)
    .execute(tx)
    .await?;
    Ok(())
}

/// Номер телефона для сравнения (`PhoneDigits`): только цифры, российский номер из 11 цифр с ведущей `8` — с
/// ведущей `7`; так `8 (900) 123-45-67` и `+79001234567` совпадают. Пустой непредставим.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhoneDigits(String);

impl PhoneDigits {
    /// Нормализует [raw]; `None`, если в строке нет ни одной цифры.
    pub fn from(raw: &str) -> Option<Self> {
        let digits: String = raw.chars().filter(char::is_ascii_digit).collect();
        if digits.is_empty() {
            return None;
        }
        Some(match digits.strip_prefix('8') {
            Some(rest) if digits.len() == 11 => Self(format!("7{rest}")),
            _ => Self(digits),
        })
    }

    /// Цифры номера.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Клиенты организации [actor], у которых есть телефон [phone] без учёта форматирования (`clientsByPhone`).
pub async fn clients_by_phone(
    actor: Actor<'_>,
    tx: &mut PgConnection,
    phone: &PhoneDigits,
) -> Result<Vec<ClientId>, AppError> {
    Ok(sqlx::query_scalar(
        "SELECT DISTINCT client_id
         FROM client_contacts
         WHERE org_id = $1 AND type = 'PHONE' AND normalized_phone(value) = $2",
    )
    .bind(actor.org_id())
    .bind(&phone.0)
    .fetch_all(tx)
    .await?)
}

/// Имя типа контакта в колонке `type` — как имя варианта в JSON (`PHONE`).
fn contact_type_name(kind: ContactType) -> String {
    match serde_json::to_value(kind) {
        Ok(serde_json::Value::String(name)) => name,
        _ => unreachable!("тип контакта пишется в JSON строкой"),
    }
}

/// Тип контакта из колонки `type`.
fn contact_type(name: &str) -> Result<ContactType, AppError> {
    serde_json::from_value(serde_json::Value::String(name.to_owned()))
        .map_err(|err| AppError::Internal(err.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contact(
        kind: ContactType,
        value: &str,
        label: Option<&str>,
        primary: bool,
    ) -> ClientContact {
        ClientContact {
            id: ClientContactId::generate(),
            kind,
            value: value.into(),
            label: label.map(str::to_owned),
            is_primary: primary,
        }
    }

    fn view(contacts: &[ClientContact]) -> Vec<(&str, Option<&str>, bool)> {
        contacts
            .iter()
            .map(|it| (it.value.as_str(), it.label.as_deref(), it.is_primary))
            .collect()
    }

    #[test]
    fn primary_goes_first_and_types_keep_their_order() {
        let stored = normalized(vec![
            contact(ContactType::Phone, "1", None, false),
            contact(ContactType::Email, "a@b", Some("  "), false),
            contact(ContactType::Phone, "2", Some(" мама "), true),
            contact(ContactType::Phone, "3", None, false),
        ])
        .unwrap();
        assert_eq!(
            view(&stored),
            vec![
                ("2", Some("мама"), true),
                ("1", None, false),
                ("3", None, false),
                ("a@b", None, true),
            ]
        );
        assert!(normalized(vec![]).unwrap().is_empty());
    }

    #[test]
    fn two_primaries_and_long_label_are_rejected() {
        let error = normalized(vec![
            contact(ContactType::Phone, "1", None, true),
            contact(ContactType::Phone, "2", None, true),
        ])
        .unwrap_err();
        assert_eq!(error.code(), "CONTACT_PRIMARY_DUPLICATE");
        let at_limit = "я".repeat(MAX_CONTACT_LABEL_LENGTH);
        assert!(
            normalized(vec![contact(
                ContactType::Phone,
                "1",
                Some(&at_limit),
                false
            )])
            .is_ok()
        );
        let over = format!("{at_limit}я");
        let error =
            normalized(vec![contact(ContactType::Phone, "1", Some(&over), false)]).unwrap_err();
        assert_eq!(error.code(), "CONTACT_LABEL_TOO_LONG");
    }

    #[test]
    fn phone_digits_match_regardless_of_format() {
        let expected = PhoneDigits("79001234567".into());
        assert_eq!(
            PhoneDigits::from("8 (900) 123-45-67"),
            Some(expected.clone())
        );
        assert_eq!(PhoneDigits::from("+7 900 123 45 67"), Some(expected));
        assert_eq!(PhoneDigits::from("8900"), Some(PhoneDigits("8900".into())));
        assert_eq!(PhoneDigits::from("нет цифр"), None);
    }
}
