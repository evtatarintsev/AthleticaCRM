# Spec Delta

## ADDED Requirements

### Requirement: Защитные заголовки ответов

Ответы всех HTTPS-хостов продукта SHALL требовать от браузера заходить на хост только по HTTPS в течение
не менее года (HSTS), SHALL запрещать браузеру угадывать тип содержимого и SHALL NOT передавать полный адрес
страницы сторонним сайтам в заголовке `Referer`. Заголовки SHALL присутствовать и на ответах с ошибкой.

#### Scenario: Ответ CRM

- **WHEN** браузер запрашивает `https://app.<домен>/clients`
- **THEN** ответ содержит `Strict-Transport-Security` со сроком не меньше года, `X-Content-Type-Options: nosniff` и `Referrer-Policy: strict-origin-when-cross-origin`

#### Scenario: Ответ API с ошибкой

- **WHEN** запрос к `https://app.<домен>/api/...` завершается ответом 404
- **THEN** ответ содержит те же защитные заголовки

#### Scenario: Виджет расписания

- **WHEN** сторонний сайт встраивает `https://app.<домен>/widget/...`
- **THEN** ответ содержит защитные заголовки, а встраивание по-прежнему разрешено
