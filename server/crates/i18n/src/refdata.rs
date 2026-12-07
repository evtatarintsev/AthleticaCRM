//! Тексты справочников: филиалы, залы, дисциплины, источники клиентов, метки посещаемости.

use crate::{Lang, Text};

/// `Messages.BranchAlreadyExists`.
pub const BRANCH_ALREADY_EXISTS: Text = Text {
    ru: "Филиал с таким названием уже существует",
    en: "Branch with this name already exists",
};

/// `Messages.BranchNotFound`.
pub const BRANCH_NOT_FOUND: Text = Text {
    ru: "Филиал не найден",
    en: "Branch not found",
};

/// `Messages.HallAlreadyExists`.
pub const HALL_ALREADY_EXISTS: Text = Text {
    ru: "Зал с таким названием уже существует",
    en: "Hall with this name already exists",
};

/// `Messages.HallNotFound`.
pub const HALL_NOT_FOUND: Text = Text {
    ru: "Зал не найден",
    en: "Hall not found",
};

/// `Messages.HallInUse`.
pub const HALL_IN_USE: Text = Text {
    ru: "Зал используется в расписании или занятиях",
    en: "Hall is used in schedule or sessions",
};

/// `Messages.DisciplineAlreadyExists`.
pub const DISCIPLINE_ALREADY_EXISTS: Text = Text {
    ru: "Дисциплина с таким названием уже существует",
    en: "Discipline with this name already exists",
};

/// `Messages.DisciplineNotFound`.
pub const DISCIPLINE_NOT_FOUND: Text = Text {
    ru: "Дисциплина не найдена",
    en: "Discipline not found",
};

/// `Messages.LeadSourceAlreadyExists`.
pub const LEAD_SOURCE_ALREADY_EXISTS: Text = Text {
    ru: "Источник с таким названием уже существует",
    en: "Lead source with this name already exists",
};

/// `Messages.LeadSourceNotFound`.
pub const LEAD_SOURCE_NOT_FOUND: Text = Text {
    ru: "Источник не найден",
    en: "Lead source not found",
};

/// `Messages.LeadSourceDescriptionTooLong`: пояснение длиннее [max] символов.
pub fn lead_source_description_too_long(lang: Lang, max: usize) -> String {
    match lang {
        Lang::Ru => format!("Пояснение не может быть длиннее {max} символов"),
        Lang::En => format!("Description cannot be longer than {max} characters"),
    }
}

/// `Messages.AttendanceLabelAlreadyExists`.
pub const ATTENDANCE_LABEL_ALREADY_EXISTS: Text = Text {
    ru: "Метка с таким названием уже существует",
    en: "Attendance label with this name already exists",
};

/// `Messages.AttendanceLabelNotFound`.
pub const ATTENDANCE_LABEL_NOT_FOUND: Text = Text {
    ru: "Метка посещаемости не найдена",
    en: "Attendance label not found",
};

/// `Messages.AttendanceLabelNameBlank`.
pub const ATTENDANCE_LABEL_NAME_BLANK: Text = Text {
    ru: "Название метки не может быть пустым",
    en: "Attendance label name must not be blank",
};
