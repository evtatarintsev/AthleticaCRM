//! Рукописная опора сгенерированных роутеров: [`Call`], разбор тела, query, path и заголовков, ответы.
//!
//! Поведение — как у роутов ktor-эмиттера и `StatusPages` Kotlin: неразбираемое тело, multipart, query,
//! path или заголовок — 400 `INVALID_REQUEST` ([`AppError::InvalidRequest`]); у повторённого параметра
//! берётся первое значение (`queryParameters["x"]`), у повторённого ключа JSON — последнее (kotlinx);
//! `void` — 200 и `{}`.

use std::collections::HashSet;

use athletica_core::errors::AppError;
use axum::Json;
use axum::body::Body;
use axum::extract::{FromRequest, FromRequestParts, Multipart, Path, Request};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::de::DeserializeOwned;
use serde::de::value::StringDeserializer;

/// Объявляет модель, которая при чтении требует объект с именованными полями.
macro_rules! json_object {
    (
        $(#[$model_attr:meta])*
        pub struct $name:ident as $remote:literal {
            $($(#[$attr:meta])* pub $field:ident: $ty:ty,)*
        }
    ) => {
        $(#[$model_attr])*
        #[derive(serde::Serialize)]
        pub struct $name {
            $($(#[$attr])* pub $field: $ty,)*
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                struct ObjectVisitor;

                impl<'de> serde::de::Visitor<'de> for ObjectVisitor {
                    type Value = $name;

                    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                        formatter.write_str("объект с именованными полями")
                    }

                    fn visit_map<M: serde::de::MapAccess<'de>>(self, map: M) -> Result<Self::Value, M::Error> {
                        #[derive(serde::Deserialize)]
                        #[serde(remote = $remote, deny_unknown_fields)]
                        struct Fields {
                            $($(#[$attr])* $field: $ty,)*
                        }

                        Fields::deserialize(serde::de::value::MapAccessDeserializer::new(map))
                    }
                }

                deserializer.deserialize_map(ObjectVisitor)
            }
        }
    };
}
pub(crate) use json_object;
use serde::{Deserialize, Deserializer, Serialize};

/// Разбирает перечисление с каноническим строковым представлением в JSON.
pub(crate) fn deserialize_string_enum<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(StringDeserializer::new(String::deserialize(deserializer)?))
}

/// Разбирает строковое перечисление или JSON null.
pub(crate) fn deserialize_optional_string_enum<'de, D, T>(
    deserializer: D,
) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<String>::deserialize(deserializer)?
        .map(|name| T::deserialize(StringDeserializer::new(name)))
        .transpose()
}

/// Разбирает поле, для которого контракт допускает единственное целочисленное значение.
pub fn deserialize_literal_i32<'de, D: Deserializer<'de>, const VALUE: i32>(
    deserializer: D,
) -> Result<i32, D::Error> {
    let value = i32::deserialize(deserializer)?;
    if value == VALUE {
        Ok(value)
    } else {
        Err(serde::de::Error::custom(format_args!(
            "expected {VALUE}, got {value}"
        )))
    }
}

/// Запрос операции и заголовки её ответа — аналог `RoutingCall`, который получает реализация Kotlin.
///
/// Реализация `XxxApi` читает из [`Call::request`] то, чего нет в аргументах операции (адрес клиента,
/// cookie, `User-Agent`, `format` выгрузки), и добавляет в [`Call::response_headers`] заголовки ответа
/// (cookie, `Content-Type` и `Content-Disposition` выгрузки, `Cache-Control`). Заголовки уходят только
/// с успешным ответом.
#[derive(Debug)]
pub struct Call {
    /// Заголовок запроса: метод, URI, заголовки и расширения.
    pub request: Parts,
    /// Заголовки, которые реализация добавляет к ответу; перекрывают заголовки по умолчанию.
    pub response_headers: HeaderMap,
}

/// Признак запроса, данные которого не должны попадать в сообщение об ошибке разбора.
#[derive(Clone, Copy)]
pub struct SensitiveRequest;

impl Call {
    /// Скрывает детали ошибки разбора для запроса с секретами.
    fn request_error(&self, error: AppError) -> AppError {
        match error {
            AppError::InvalidRequest(_)
                if self.request.extensions.get::<SensitiveRequest>().is_some() =>
            {
                AppError::InvalidRequest("некорректный запрос".into())
            }
            error => error,
        }
    }

    /// Разделяет запрос [request] на [`Call`] и тело.
    pub fn new(request: Request) -> (Self, Body) {
        let (request, body) = request.into_parts();
        let call = Self {
            request,
            response_headers: HeaderMap::new(),
        };
        (call, body)
    }

    /// Запрос с телом [body] и заголовками и расширениями исходного: по ним экстракторы axum проверяют
    /// `Content-Type` и снятый лимит тела.
    fn with_body(&self, body: Body) -> Request {
        let mut request = Request::new(body);
        *request.headers_mut() = self.request.headers.clone();
        *request.extensions_mut() = self.request.extensions.clone();
        request
    }
}

/// JSON-тело запроса типа `T` — аналог `call.receive<T>()`; неизвестные поля игнорируются.
pub async fn json<T: DeserializeOwned>(call: &Call, body: Body) -> Result<T, AppError> {
    let Json(value) = Json::<serde_json::Value>::from_request(call.with_body(body), &())
        .await
        .map_err(|error| call.request_error(error.into()))?;
    from_json(value).map_err(|error| call.request_error(error))
}

/// `T` из разобранного JSON [value]. Через [`serde_json::Value`]: у повторённого ключа объекта остаётся
/// последнее значение, как у kotlinx, — serde по тексту отвечает на повтор ошибкой.
pub fn from_json<T: DeserializeOwned>(value: serde_json::Value) -> Result<T, AppError> {
    serde_json::from_value(value).map_err(|err| AppError::InvalidRequest(err.to_string()))
}

/// Тело `multipart/form-data`: поля читает реализация, ошибка чтения поля — тоже 400 (`From<MultipartError>`).
pub async fn multipart(call: &Call, body: Body) -> Result<Multipart, AppError> {
    Ok(Multipart::from_request(call.with_body(body), &()).await?)
}

/// Параметры query операции в структуре `T`.
pub fn query<T: DeserializeOwned>(call: &Call) -> Result<T, AppError> {
    let query = call.request.uri.query().unwrap_or_default();
    first_wins(form_urlencoded::parse(query.as_bytes())).map_err(|error| call.request_error(error))
}

/// Параметры-заголовки операции в структуре `T`; имена полей — в нижнем регистре.
pub fn header<T: DeserializeOwned>(call: &Call) -> Result<T, AppError> {
    first_wins(call.request.headers.iter().map(|(name, value)| {
        (
            name.as_str().into(),
            String::from_utf8_lossy(value.as_bytes()),
        )
    }))
}

/// Параметры пути операции в структуре `T`.
pub async fn path<T: DeserializeOwned + Send>(call: &mut Call) -> Result<T, AppError> {
    let Path(value) = Path::<T>::from_request_parts(&mut call.request, &()).await?;
    Ok(value)
}

/// Структура `T` из пар имя–значение; у повторённого имени — первое значение, как `Parameters.get` Ktor.
/// Значения разбирает serde как строки: числа и `true`/`false` — из текста, ID и даты — своим разбором.
fn first_wins<'a, T: DeserializeOwned>(
    pairs: impl Iterator<Item = (std::borrow::Cow<'a, str>, std::borrow::Cow<'a, str>)>,
) -> Result<T, AppError> {
    let mut seen = HashSet::new();
    let mut form = form_urlencoded::Serializer::new(String::new());
    pairs.for_each(|(name, value)| {
        if seen.insert(name.clone()) {
            form.append_pair(&name, &value);
        }
    });
    serde_urlencoded::from_str(&form.finish())
        .map_err(|err| AppError::InvalidRequest(err.to_string()))
}

/// JSON-ответ со статусом [status] — аналог `call.respond(result)`.
pub fn json_response<T: Serialize>(call: Call, status: StatusCode, value: &T) -> Response {
    (status, call.response_headers, Json(value)).into_response()
}

/// Текстовый ответ — `call.respond(String)` Ktor отвечает `text/plain`.
pub fn text_response(call: Call, status: StatusCode, value: String) -> Response {
    (status, call.response_headers, value).into_response()
}

/// Файл в ответе — аналог `call.respondBytes`: тип [content_type] из спеки; если спека даёт несколько
/// типов, `Content-Type` ставит реализация.
pub fn bytes_response(
    mut call: Call,
    status: StatusCode,
    content_type: Option<&'static str>,
    bytes: Vec<u8>,
) -> Response {
    if let Some(content_type) = content_type {
        call.response_headers
            .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    }
    (status, call.response_headers, bytes).into_response()
}

/// Ответ `void` с телом `{}` — `call.respond(Unit)` Ktor с JSON.
pub fn unit_response(call: Call, status: StatusCode) -> Response {
    json_response(call, status, &serde_json::json!({}))
}

/// Ответ `void` без тела.
pub fn empty_response(call: Call, status: StatusCode) -> Response {
    (status, call.response_headers).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call_with(content_type: &'static str) -> Call {
        let (mut call, _) = Call::new(Request::new(Body::empty()));
        call.response_headers
            .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
        call
    }

    #[test]
    fn file_content_type_comes_from_spec_or_implementation() {
        let xlsx = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
        let response = bytes_response(call_with(xlsx), StatusCode::OK, None, vec![1]);
        assert_eq!(response.headers()[header::CONTENT_TYPE], xlsx);
        assert_eq!(
            response
                .headers()
                .get_all(header::CONTENT_TYPE)
                .iter()
                .count(),
            1
        );

        let response = bytes_response(call_with(xlsx), StatusCode::OK, Some("text/csv"), vec![1]);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "text/csv");

        let (call, _) = Call::new(Request::new(Body::empty()));
        let response = bytes_response(call, StatusCode::OK, None, vec![1]);
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "application/octet-stream"
        );
    }
}
