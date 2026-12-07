//! Тексты посещаемости: журнал занятия, проведение, период отчёта.
//!
//! Метки посещаемости — [`crate::refdata`], `Messages.ClientNotFound` — [`crate::clients::CLIENT_NOT_FOUND`].

use crate::Text;

/// `Messages.AttendanceLabelNotApplicable`.
pub const ATTENDANCE_LABEL_NOT_APPLICABLE: Text = Text {
    ru: "Метка не применима к выбранному состоянию отметки",
    en: "Label is not applicable to the selected attendance state",
};

/// `Messages.AttendanceLabelArchived`.
pub const ATTENDANCE_LABEL_ARCHIVED: Text = Text {
    ru: "Архивную метку нельзя назначить новой отметке",
    en: "Archived label cannot be assigned to a new mark",
};

/// `Messages.AttendanceParticipantNotFound`.
pub const ATTENDANCE_PARTICIPANT_NOT_FOUND: Text = Text {
    ru: "Клиент не числится в составе занятия",
    en: "Client is not a participant of the session",
};

/// `Messages.AttendanceParticipantAlreadyExists`.
pub const ATTENDANCE_PARTICIPANT_ALREADY_EXISTS: Text = Text {
    ru: "Клиент уже числится в составе занятия",
    en: "Client is already a participant of the session",
};

/// `Messages.AttendanceCannotRemoveRegular`.
pub const ATTENDANCE_CANNOT_REMOVE_REGULAR: Text = Text {
    ru: "Постоянного участника группы нельзя убрать из состава занятия",
    en: "A regular group member cannot be removed from the session",
};

/// `Messages.AttendanceJournalClosed`.
pub const ATTENDANCE_JOURNAL_CLOSED: Text = Text {
    ru: "Состав можно менять только у запланированного занятия",
    en: "Participants can only be changed for a scheduled session",
};

/// `Messages.AttendanceSessionCancelled`.
pub const ATTENDANCE_SESSION_CANCELLED: Text = Text {
    ru: "Занятие отменено, журнал недоступен",
    en: "Session is cancelled, the journal is unavailable",
};

/// `Messages.AttendanceCannotUnmarkCompleted`.
pub const ATTENDANCE_CANNOT_UNMARK_COMPLETED: Text = Text {
    ru: "В проведённом занятии отметку нельзя снять",
    en: "A mark cannot be cleared in a completed session",
};

/// `Messages.SessionJournalIncomplete`.
pub const SESSION_JOURNAL_INCOMPLETE: Text = Text {
    ru: "Журнал не заполнен: есть неотмеченные участники",
    en: "The journal is incomplete: some participants are not marked",
};

/// `Messages.SessionNotStarted`.
pub const SESSION_NOT_STARTED: Text = Text {
    ru: "Занятие ещё не началось",
    en: "The session has not started yet",
};

/// `Messages.SessionNotFound`.
pub const SESSION_NOT_FOUND: Text = Text {
    ru: "Занятие не найдено",
    en: "Session not found",
};

/// `Messages.InvalidAttendancePeriod`.
pub const INVALID_ATTENDANCE_PERIOD: Text = Text {
    ru: "Конец периода раньше начала",
    en: "Period end is before its start",
};

/// `Messages.AttendancePeriodTooLong`.
pub const ATTENDANCE_PERIOD_TOO_LONG: Text = Text {
    ru: "Период посещаемости не может быть длиннее года",
    en: "Attendance period cannot exceed one year",
};
