//! Статьи справки для сотрудников — аналог `help/HelpArticles.kt`. Набор `resources/help/<язык>/` (оглавление
//! `index.json` и файлы `<id>.md`) встроен в бинарник (`include_dir`, design.md, D14) и читается один раз при сборке
//! [`crate::state::AppState`]; нецелостный набор — ошибка запуска, как исключение конструктора Kotlin. Справку читает
//! ассистент (оглавление в инструкции модели и инструмент `help_article`); маршруты `HelpApi` — задача 12.3.

use std::collections::{BTreeSet, HashMap};

use anyhow::{Context, bail, ensure};
use athletica_core::lang::Lang;
use include_dir::{Dir, include_dir};
use serde::Deserialize;

/// Набор справки в бинарнике.
static HELP: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/../../resources/help");

/// Статья справки на одном языке.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelpArticle {
    /// Идентификатор статьи, общий для всех языков; совпадает с именем файла без `.md`.
    pub id: String,
    /// Заголовок — первая строка файла `# …` без решётки.
    pub title: String,
    /// Заголовок раздела оглавления, в который входит статья.
    pub section: String,
    /// Текст статьи в markdown без строки заголовка.
    pub markdown: String,
}

/// Раздел оглавления справки.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelpSection {
    /// Заголовок раздела.
    pub title: String,
    /// Статьи раздела в порядке показа.
    pub articles: Vec<HelpArticle>,
}

/// Раздел в `index.json`.
#[derive(Deserialize)]
struct IndexSection {
    /// Заголовок раздела.
    title: String,
    /// Идентификаторы статей раздела в порядке показа.
    articles: Vec<String>,
}

/// Справка на всех языках.
#[derive(Debug)]
pub struct HelpArticles {
    /// Оглавление по языку.
    sections: HashMap<Lang, Vec<HelpSection>>,
}

impl HelpArticles {
    /// Читает встроенный набор; нет оглавления или файла, файл без заголовка, повтор статьи в оглавлении или разный
    /// состав статей на языках — ошибка.
    pub fn load() -> anyhow::Result<Self> {
        Self::from_dir(&HELP)
    }

    /// Справка из каталога [dir] с подкаталогами языков.
    fn from_dir(dir: &Dir<'_>) -> anyhow::Result<Self> {
        let mut sections = HashMap::new();
        for lang in Lang::ALL {
            sections.insert(lang, read_sections(dir, lang)?);
        }
        let ids = |lang: Lang| -> BTreeSet<String> {
            sections[&lang]
                .iter()
                .flat_map(|section: &HelpSection| section.articles.iter().map(|it| it.id.clone()))
                .collect()
        };
        let reference = ids(Lang::Ru);
        for lang in Lang::ALL {
            let articles = ids(lang);
            let missing: Vec<_> = reference.difference(&articles).collect();
            let extra: Vec<_> = articles.difference(&reference).collect();
            ensure!(
                missing.is_empty() && extra.is_empty(),
                "Справка {}: нет статей {missing:?}, лишние статьи {extra:?} относительно ru",
                lang.code()
            );
        }
        Ok(Self { sections })
    }

    /// Оглавление справки на языке [lang]: разделы со статьями в порядке показа.
    pub fn contents(&self, lang: Lang) -> &[HelpSection] {
        self.sections.get(&lang).map_or(&[], Vec::as_slice)
    }

    /// Статья [id] на языке [lang]; `None`, если такой статьи нет.
    pub fn article(&self, lang: Lang, id: &str) -> Option<&HelpArticle> {
        self.contents(lang)
            .iter()
            .flat_map(|section| &section.articles)
            .find(|article| article.id == id)
    }
}

/// Разделы справки на языке [lang] из каталога [dir].
fn read_sections(dir: &Dir<'_>, lang: Lang) -> anyhow::Result<Vec<HelpSection>> {
    let code = lang.code();
    let index: Vec<IndexSection> =
        serde_json::from_str(resource(dir, &format!("{code}/index.json"))?)
            .with_context(|| format!("Справка {code}: index.json не разобран"))?;
    let mut seen = BTreeSet::new();
    let mut sections = Vec::with_capacity(index.len());
    for section in index {
        let mut articles = Vec::with_capacity(section.articles.len());
        for id in section.articles {
            ensure!(
                seen.insert(id.clone()),
                "Справка {code}: статья повторяется в index.json"
            );
            let text = resource(dir, &format!("{code}/{id}.md"))?;
            let (heading, rest) = text.split_once('\n').unwrap_or((text, ""));
            let Some(title) = heading.strip_prefix("# ").filter(|it| !it.is_empty()) else {
                bail!("Справка {code}: статья {id} не начинается с заголовка «# …»");
            };
            articles.push(HelpArticle {
                id,
                title: title.trim().to_owned(),
                section: section.title.clone(),
                markdown: rest.trim().to_owned(),
            });
        }
        sections.push(HelpSection {
            title: section.title,
            articles,
        });
    }
    Ok(sections)
}

/// Текст файла [path] каталога [dir].
fn resource<'a>(dir: &'a Dir<'_>, path: &str) -> anyhow::Result<&'a str> {
    dir.get_file(path)
        .and_then(|file| file.contents_utf8())
        .with_context(|| format!("Справка: нет файла help/{path}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_set_is_complete_and_readable() {
        let help = HelpArticles::load().unwrap();
        let ru = help.article(Lang::Ru, "client-extra-info").unwrap();
        assert!(!ru.title.is_empty());
        assert!(!ru.markdown.starts_with('#'));
        assert_ne!(
            help.article(Lang::En, "client-extra-info").unwrap().title,
            ru.title
        );
        assert!(help.article(Lang::Ru, "no-such-article").is_none());
        assert_eq!(help.contents(Lang::Ru)[0].title, "Клиенты");
    }

    /// Пока Kotlin отдаёт ту же справку, копия в `server-rs/resources/help` не должна расходиться с ней.
    #[test]
    fn embedded_set_matches_kotlin_resources() {
        let kotlin = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../server/src/main/resources/help");
        let mut files = Vec::new();
        for lang in Lang::ALL {
            for entry in std::fs::read_dir(kotlin.join(lang.code())).unwrap() {
                files.push(format!(
                    "{}/{}",
                    lang.code(),
                    entry.unwrap().file_name().to_string_lossy()
                ));
            }
        }
        let embedded = HELP.dirs().flat_map(Dir::files).count();
        assert_eq!(embedded, files.len());
        for path in files {
            assert_eq!(
                HELP.get_file(&path).and_then(|it| it.contents_utf8()),
                Some(
                    std::fs::read_to_string(kotlin.join(&path))
                        .unwrap()
                        .as_str()
                ),
                "{path}"
            );
        }
    }
}
