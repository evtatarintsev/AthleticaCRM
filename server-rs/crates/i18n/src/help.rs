//! Тексты справки для сотрудников.

use crate::Text;

/// `HELP_ARTICLE_NOT_FOUND`: статьи справки с таким `id` нет — `HelpArticleNotFound`.
pub const HELP_ARTICLE_NOT_FOUND: Text = Text {
    ru: "Статья справки не найдена",
    en: "Help article not found",
};
