package org.athletica.crm.api.schemas.clientapp

import kotlinx.serialization.Serializable

/** Запрос кода входа в кабинет в Telegram на номер [phone] в любом формате. */
@Serializable
data class ClientAppRequestCodeRequest(
    val phone: String,
)

/**
 * Ответ на запрос кода — одинаковый для любого номера и без способа доставки.
 * [sent] — код выпущен; `false` — лимит частоты, новый код не выпускался.
 * [retryAfterSeconds] — через сколько секунд можно запросить следующий код.
 * [termsVersion] — текущая версия условий использования: её кабинет передаёт во входе после принятия.
 */
@Serializable
data class ClientAppRequestCodeResponse(
    val sent: Boolean,
    val retryAfterSeconds: Long,
    val termsVersion: String,
)

/** Запрос входа звонком на номер [phone] в любом формате. */
@Serializable
data class ClientAppRequestCallRequest(
    val phone: String,
)

/**
 * Ответ на запрос звонка — одинаковый для любого российского номера.
 * [started] — проверка запущена; `false` — лимит частоты, звонок не запускался.
 * [retryAfterSeconds] — через сколько секунд можно запросить следующий код или звонок.
 * [callPhone] — номер, на который нужно позвонить (только цифры с кодом страны), [callPhoneHtml] — он же ссылкой
 * от sms.ru; оба `null`, если звонок не запущен. [expiresInSeconds] — сколько действует проверка.
 * [termsVersion] — текущая версия условий использования, как в [ClientAppRequestCodeResponse].
 */
@Serializable
data class ClientAppRequestCallResponse(
    val started: Boolean,
    val retryAfterSeconds: Long,
    val callPhone: String?,
    val callPhoneHtml: String?,
    val expiresInSeconds: Long,
    val termsVersion: String,
)

/**
 * Вход по номеру [phone] и коду [code]; без кода — по последней проверке звонком: пока звонка нет, ответ
 * `CLIENT_APP_CALL_PENDING`. [acceptedTermsVersion] — версия условий, которую человек
 * принял на экране; без неё вход с верным кодом аккаунта, не принявшего текущую версию,
 * отвечает `CLIENT_APP_TERMS_REQUIRED` без погашения кода.
 */
@Serializable
data class ClientAppLoginRequest(
    val phone: String,
    val code: String? = null,
    val acceptedTermsVersion: String? = null,
)

/**
 * Токены сеанса мобильного приложения в теле ответа: [accessToken] — для заголовка
 * `Authorization: Bearer`, [refreshToken] — для `/client-app/auth/mobile/refresh`.
 * Веб-кабинет получает те же токены только в HttpOnly cookie.
 */
@Serializable
data class ClientAppTokensResponse(
    val accessToken: String,
    val refreshToken: String,
)

/** Обновление сеанса мобильного приложения по refresh токену [refreshToken]. */
@Serializable
data class ClientAppRefreshRequest(
    val refreshToken: String,
)

/** Документ для показа в приложении клиента — текст [markdown]. */
@Serializable
data class ClientAppDocumentResponse(
    val markdown: String,
)
