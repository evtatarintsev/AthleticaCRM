//! Импорт клиентов ассистентом — аналог `assistant/imports/`: строки файла или фото получаются без модели
//! помощника ([`files`], [`recognizer`]), модель только сопоставляет колонки, сервер применяет сопоставление ко
//! всем строкам ([`rows`]) и показывает карточку пакета ([`drafts`]).

pub mod drafts;
pub mod files;
pub mod recognizer;
pub mod rows;
pub mod source;
