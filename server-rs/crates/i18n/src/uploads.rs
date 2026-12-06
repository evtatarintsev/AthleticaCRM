//! Тексты загрузки файлов.

use crate::Text;

/// `Messages.EmptyFile`.
pub const EMPTY_FILE: Text = Text {
    ru: "Файл не может быть пустым",
    en: "File cannot be empty",
};

/// `Messages.FileNotInRequest`.
pub const FILE_NOT_IN_REQUEST: Text = Text {
    ru: "Файл не найден в запросе",
    en: "File not found in request",
};

/// `Messages.UploadNotFound`.
pub const UPLOAD_NOT_FOUND: Text = Text {
    ru: "Загрузка не найдена",
    en: "Upload not found",
};
