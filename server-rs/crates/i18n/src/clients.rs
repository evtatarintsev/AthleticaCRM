//! Тексты раздела «Клиенты»: клиенты, документы, заметки, медицинские справки.

use crate::{Lang, Text};

/// `Messages.ClientNotFound`.
pub const CLIENT_NOT_FOUND: Text = Text {
    ru: "Клиент не найден",
    en: "Client not found",
};

/// `Messages.ClientAlreadyExists`.
pub const CLIENT_ALREADY_EXISTS: Text = Text {
    ru: "Клиент с таким идентификатором уже существует",
    en: "Client with this ID already exists",
};

/// `Messages.InvalidClientSort`.
pub const INVALID_CLIENT_SORT: Text = Text {
    ru: "Некорректная сортировка: поля не должны повторяться, а сортировка по ближайшему дню рождения требует фильтр по дню рождения",
    en: "Invalid sort: fields must not repeat, and sorting by next birthday requires a birthday filter",
};

/// `Messages.ClientDocNameRequired`.
pub const CLIENT_DOC_NAME_REQUIRED: Text = Text {
    ru: "Название документа не может быть пустым",
    en: "Document name cannot be empty",
};

/// `Messages.ClientDocNameTooLong`: название документа длиннее [max] символов.
pub fn client_doc_name_too_long(lang: Lang, max: usize) -> String {
    match lang {
        Lang::Ru => format!("Название документа не может быть длиннее {max} символов"),
        Lang::En => format!("Document name cannot be longer than {max} characters"),
    }
}

/// `Messages.GroupNotFound`.
pub const GROUP_NOT_FOUND: Text = Text {
    ru: "Группа не найдена",
    en: "Group not found",
};

/// `Messages.MedicalCertificateDocName` — название документа справки в «Документах».
pub const MEDICAL_CERTIFICATE_DOC_NAME: Text = Text {
    ru: "Медицинская справка",
    en: "Medical certificate",
};

/// `Messages.NoPendingMedicalCertificate`.
pub const NO_PENDING_MEDICAL_CERTIFICATE: Text = Text {
    ru: "Нет справки на проверке",
    en: "There is no certificate awaiting review",
};

/// `Messages.MedicalCertificatesDisabled`.
pub const MEDICAL_CERTIFICATES_DISABLED: Text = Text {
    ru: "Контроль медицинских справок выключен в настройках организации",
    en: "Medical certificate tracking is turned off in the organization settings",
};

/// `FinanceAccessDenied` — отказ в финансовой операции (`requireFinancePermission`).
pub const FINANCE_ACCESS_DENIED: Text = Text {
    ru: "Недостаточно прав для финансовой операции",
    en: "You do not have permission for this financial operation",
};

/// `LedgerValidationMessage` — запись нарушает правила главной книги (`ledgerError`).
pub const LEDGER_VALIDATION: Text = Text {
    ru: "Операция нарушает правила главной книги",
    en: "The operation violates ledger rules",
};
