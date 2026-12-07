//! Раздел 8 «Ассистент и справка», часть «Справка» — набор статей (аналог `help/HelpArticles.kt`) и реализация
//! `HelpApi` (аналог `routes/HelpRoutes.kt`).
//!
//! Статьи — markdown в [`resources/help/<lang>/`](../../../resources/help), встроенные в бинарник: оглавление
//! `index.json` и файлы `<id>.md`. Тот же набор читает ассистент (инструмент `help_article`) — через [`contents`]
//! и [`article`]. Ответ не зависит от организации, к базе не обращается.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock};

use api::generated::help::{HelpApi, help_routes};
use api::generated::models::{
    HelpArticleLinkSchema, HelpArticleResponse, HelpListResponse, HelpSectionSchema,
};
use api::support::Call;
use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::AppError;
use athletica_core::lang::Lang;
use axum::Router;
use i18n::help::HELP_ARTICLE_NOT_FOUND;
use include_dir::{Dir, include_dir};
use serde::Deserialize;

use crate::state::AppState;

// shortcut: include_dir на стабильном Rust отслеживает только уже встроенные файлы — новый файл без правки
// `index.json` попадёт в бинарник после `cargo clean`; CI собирает с нуля.
/// Файлы справки `resources/help`, встроенные в бинарник.
static HELP_DIR: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/../../resources/help");

/// Оглавления справки на каждом языке, прочитанные один раз; набор не целостный — паника (сервер не стартует).
static HELP: LazyLock<HashMap<Lang, Vec<HelpSection>>> = LazyLock::new(load);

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
#[serde(deny_unknown_fields)]
struct IndexSection {
    /// Заголовок раздела.
    title: String,
    /// Идентификаторы статей раздела в порядке показа.
    articles: Vec<String>,
}

/// Оглавление справки на языке [lang]: разделы со статьями в порядке показа.
pub fn contents(lang: Lang) -> &'static [HelpSection] {
    HELP.get(&lang).map_or(&[], Vec::as_slice)
}

/// Статья [id] на языке [lang]; `None`, если такой статьи нет.
pub fn article(lang: Lang, id: &str) -> Option<&'static HelpArticle> {
    contents(lang)
        .iter()
        .flat_map(|section| &section.articles)
        .find(|it| it.id == id)
}

/// Маршруты справки над состоянием [state]; набор статей читается и проверяется при сборке маршрутов — при старте.
pub fn routes(state: &Arc<AppState>) -> Router {
    LazyLock::force(&HELP);
    help_routes(state.clone(), state.clone())
}

impl HelpApi for AppState {
    async fn list(&self, _: &mut Call, ctx: EmployeeCtx) -> Result<HelpListResponse, AppError> {
        Ok(HelpListResponse {
            sections: contents(ctx.lang)
                .iter()
                .map(|section| HelpSectionSchema {
                    title: section.title.clone(),
                    articles: section
                        .articles
                        .iter()
                        .map(|it| HelpArticleLinkSchema {
                            id: it.id.clone(),
                            title: it.title.clone(),
                        })
                        .collect(),
                })
                .collect(),
        })
    }

    async fn article(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        id: String,
    ) -> Result<HelpArticleResponse, AppError> {
        let article = athletica_core::ensure_some!(
            article(ctx.lang, &id),
            "HELP_ARTICLE_NOT_FOUND",
            HELP_ARTICLE_NOT_FOUND.get(ctx.lang)
        );
        Ok(HelpArticleResponse {
            id: article.id.clone(),
            title: article.title.clone(),
            section: article.section.clone(),
            markdown: article.markdown.clone(),
        })
    }
}

/// Справка на всех языках; состав статей на каждом языке совпадает с языком по умолчанию, иначе паника.
fn load() -> HashMap<Lang, Vec<HelpSection>> {
    let help: HashMap<Lang, Vec<HelpSection>> = Lang::ALL
        .iter()
        .map(|&lang| (lang, sections(lang)))
        .collect();
    let ids = |lang: &Lang| -> HashSet<String> {
        help[lang]
            .iter()
            .flat_map(|section| section.articles.iter().map(|it| it.id.clone()))
            .collect()
    };
    let reference = ids(&Lang::default());
    Lang::ALL.iter().for_each(|lang| {
        let articles = ids(lang);
        let missing: Vec<_> = reference.difference(&articles).collect();
        let extra: Vec<_> = articles.difference(&reference).collect();
        assert!(
            missing.is_empty() && extra.is_empty(),
            "Справка {}: нет статей {missing:?}, лишние статьи {extra:?} относительно {}",
            lang.code(),
            Lang::default().code()
        );
    });
    help
}

/// Разделы справки на языке [lang] по `index.json`; статья повторяется — паника.
fn sections(lang: Lang) -> Vec<HelpSection> {
    let code = lang.code();
    let index: Vec<IndexSection> = serde_json::from_str(text(&format!("{code}/index.json")))
        .unwrap_or_else(|err| panic!("Справка {code}: index.json не разобран: {err}"));
    let mut seen = HashSet::new();
    assert!(
        index
            .iter()
            .flat_map(|section| &section.articles)
            .all(|id| seen.insert(id)),
        "Справка {code}: статья повторяется в index.json"
    );
    index
        .into_iter()
        .map(|section| HelpSection {
            articles: section
                .articles
                .iter()
                .map(|id| parse_article(lang, id, &section.title))
                .collect(),
            title: section.title,
        })
        .collect()
}

/// Статья [id] раздела [section] на языке [lang]; файл не начинается с заголовка `# …` — паника.
fn parse_article(lang: Lang, id: &str, section: &str) -> HelpArticle {
    let text = text(&format!("{}/{id}.md", lang.code()));
    let heading = text.lines().next().unwrap_or_default();
    let title = heading
        .strip_prefix("# ")
        .filter(|rest| !rest.is_empty())
        .unwrap_or_else(|| {
            panic!(
                "Справка {}: статья {id} не начинается с заголовка «# …»",
                lang.code()
            )
        });
    HelpArticle {
        id: id.into(),
        title: title.trim().into(),
        section: section.into(),
        markdown: text
            .split_once('\n')
            .map_or("", |(_, rest)| rest)
            .trim()
            .into(),
    }
}

/// Текст файла справки по пути [path] относительно `help/`; нет файла — паника.
fn text(path: &str) -> &'static str {
    HELP_DIR
        .get_file(path)
        .and_then(|file| file.contents_utf8())
        .unwrap_or_else(|| panic!("Справка: нет файла help/{path}"))
}

#[cfg(test)]
mod tests {
    use athletica_core::auth::{AuthResolver, ClientAccountCtx};
    use athletica_core::ids::OrgId;
    use athletica_core::testing::employee_ctx;
    use axum::body::Body;
    use axum::http::request::Parts;
    use axum::http::{Request, StatusCode};
    use serde_json::Value;
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    use super::*;
    use crate::config::Config;

    /// Статья не длиннее этого числа символов — помещается во вход ассистента.
    const MAX_ARTICLE_CHARS: usize = 6000;

    /// Идентификаторы статей оглавления на языке [lang] в порядке показа по разделам.
    fn ids(lang: Lang) -> Vec<Vec<&'static str>> {
        contents(lang)
            .iter()
            .map(|section| section.articles.iter().map(|it| it.id.as_str()).collect())
            .collect()
    }

    #[test]
    fn every_listed_article_has_title_and_text() {
        Lang::ALL.iter().for_each(|&lang| {
            let articles: Vec<_> = contents(lang).iter().flat_map(|s| &s.articles).collect();
            assert!(!articles.is_empty(), "Справка {} пуста", lang.code());
            articles.iter().for_each(|it| {
                assert!(
                    !it.title.trim().is_empty(),
                    "{}: {} без заголовка",
                    lang.code(),
                    it.id
                );
                assert!(
                    !it.markdown.trim().is_empty(),
                    "{}: {} без текста",
                    lang.code(),
                    it.id
                );
                assert_eq!(article(lang, &it.id), Some(*it));
            });
        });
    }

    #[test]
    fn no_files_outside_index() {
        let mut langs: Vec<_> = HELP_DIR
            .dirs()
            .map(|dir| dir.path().to_string_lossy().into_owned())
            .collect();
        langs.sort();
        let mut expected: Vec<_> = Lang::ALL
            .iter()
            .map(|lang| lang.code().to_owned())
            .collect();
        expected.sort();
        assert_eq!(langs, expected, "каталоги help/ — по одному на язык");
        assert_eq!(
            HELP_DIR.files().count(),
            0,
            "в help/ нет файлов вне каталогов языков"
        );
        Lang::ALL.iter().for_each(|&lang| {
            let dir = HELP_DIR.get_dir(lang.code()).unwrap();
            assert_eq!(
                dir.dirs().count(),
                0,
                "в help/{} нет подкаталогов",
                lang.code()
            );
            let listed: HashSet<String> = ids(lang)
                .concat()
                .iter()
                .map(|id| format!("{}/{id}.md", lang.code()))
                .chain([format!("{}/index.json", lang.code())])
                .collect();
            let files: HashSet<String> = dir
                .files()
                .map(|file| file.path().to_string_lossy().into_owned())
                .collect();
            let extra: Vec<_> = files.difference(&listed).collect();
            assert!(extra.is_empty(), "файлы не попали в index.json: {extra:?}");
        });
    }

    #[test]
    fn index_structure_is_same_in_all_languages() {
        let reference = ids(Lang::default());
        Lang::ALL.iter().for_each(|&lang| {
            assert_eq!(
                ids(lang),
                reference,
                "Справка {}: оглавление отличается",
                lang.code()
            );
        });
    }

    #[test]
    fn links_between_articles_lead_to_existing_articles() {
        Lang::ALL.iter().for_each(|&lang| {
            contents(lang)
                .iter()
                .flat_map(|s| &s.articles)
                .for_each(|it| {
                    it.markdown
                        .match_indices("](/help/")
                        .for_each(|(at, link)| {
                            let target: String = it.markdown[at + link.len()..]
                                .chars()
                                .take_while(|c| !matches!(c, ')' | '#' | '?') && !c.is_whitespace())
                                .collect();
                            assert!(
                                article(lang, &target).is_some(),
                                "Справка {}: статья {} ссылается на /help/{target}, которой нет",
                                lang.code(),
                                it.id
                            );
                        });
                });
        });
    }

    #[test]
    fn article_fits_assistant_input() {
        Lang::ALL.iter().for_each(|&lang| {
            contents(lang).iter().flat_map(|s| &s.articles).for_each(|it| {
                let chars = it.markdown.chars().count();
                assert!(
                    chars <= MAX_ARTICLE_CHARS,
                    "Справка {}: статья {} длиннее {MAX_ARTICLE_CHARS} символов ({chars}), разделите её",
                    lang.code(),
                    it.id
                );
            });
        });
    }

    #[test]
    fn unknown_article_is_none() {
        assert_eq!(article(Lang::Ru, "no-such-article"), None);
    }

    /// Резолвер с сотрудником на языке [`Fixed::0`].
    struct Fixed(Lang);

    impl AuthResolver for Fixed {
        async fn employee(&self, _: &Parts) -> Result<EmployeeCtx, AppError> {
            Ok(EmployeeCtx {
                lang: self.0,
                ..employee_ctx(OrgId::generate())
            })
        }

        async fn client_account(&self, _: &Parts) -> Result<ClientAccountCtx, AppError> {
            Err(AppError::Unauthorized)
        }
    }

    fn state() -> Arc<AppState> {
        let db = PgPoolOptions::new()
            .connect_lazy("postgres://localhost/unused")
            .unwrap();
        Arc::new(AppState::new(&Config::from_lookup(|_| None).unwrap(), db).unwrap())
    }

    /// Ответ приложения [app] на GET [uri]: статус и тело JSON.
    async fn get(app: Router, uri: &str) -> (StatusCode, Value) {
        let request = Request::builder().uri(uri).body(Body::empty()).unwrap();
        let response = app.oneshot(request).await.unwrap();
        let status = response.status();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
    }

    #[tokio::test]
    async fn contents_and_article_in_employee_language() {
        for lang in Lang::ALL {
            let app = crate::http::with_error_handling(help_routes(state(), Arc::new(Fixed(lang))));
            let (status, list) = get(app.clone(), "/api/help/list").await;
            assert_eq!(status, StatusCode::OK);
            let titles: Vec<_> = contents(lang).iter().map(|s| s.title.as_str()).collect();
            let listed: Vec<_> = list["sections"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| s["title"].as_str().unwrap())
                .collect();
            assert_eq!(listed, titles);
            assert_eq!(
                list["sections"][0]["articles"][0]["id"],
                contents(lang)[0].articles[0].id
            );

            let first = &contents(lang)[0].articles[0];
            let (status, body) = get(app, &format!("/api/help/article?id={}", first.id)).await;
            assert_eq!(status, StatusCode::OK);
            assert_eq!(
                body,
                serde_json::json!({
                    "id": first.id,
                    "title": first.title,
                    "section": first.section,
                    "markdown": first.markdown,
                })
            );
        }
    }

    #[tokio::test]
    async fn unknown_article_is_help_article_not_found() {
        let app = crate::http::with_error_handling(help_routes(state(), Arc::new(Fixed(Lang::En))));
        let (status, body) = get(app, "/api/help/article?id=no-such-article").await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(body["code"], "HELP_ARTICLE_NOT_FOUND");
        assert_eq!(body["message"], "Help article not found");
    }

    #[tokio::test]
    async fn without_session_is_unauthorized() {
        let app = crate::app(state());
        assert_eq!(
            get(app.clone(), "/api/help/list").await.0,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            get(app, "/api/help/article?id=client-create").await.0,
            StatusCode::UNAUTHORIZED
        );
    }
}
