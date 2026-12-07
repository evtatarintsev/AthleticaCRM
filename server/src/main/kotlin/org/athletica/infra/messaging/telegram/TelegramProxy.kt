package org.athletica.infra.messaging.telegram

import java.net.URI
import java.net.URISyntaxException

/** Вид исходящего прокси для запросов к Bot API. */
enum class TelegramProxyType {
    /** HTTP-прокси (CONNECT). */
    HTTP,

    /** SOCKS5-прокси. */
    SOCKS5,
}

/** Логин и пароль прокси. */
data class ProxyCredentials(
    val username: String,
    val password: String,
) {
    override fun toString(): String = "ProxyCredentials(username=$username, password=***)"
}

/** Исходящий прокси для запросов к Bot API. */
data class TelegramProxy(
    /** Вид прокси. */
    val type: TelegramProxyType,
    /** Хост прокси. */
    val host: String,
    /** Порт прокси. */
    val port: Int,
    /** Логин и пароль; `null` — прокси без аутентификации. */
    val credentials: ProxyCredentials?,
) {
    companion object {
        /**
         * Разбирает список прокси из строки [raw] — URL через запятую, например
         * `socks5://user:pass@host:1080,http://host2:3128`. Пустая строка — пустой список (прямой доступ).
         * Неизвестная схема, отсутствие хоста или порта — [IllegalArgumentException] с описанием записи (без пароля).
         */
        fun parseList(raw: String): List<TelegramProxy> = raw.split(',').map { it.trim() }.filter { it.isNotEmpty() }.map { parse(it) }

        /** Разбирает одну запись прокси [entry]. */
        private fun parse(entry: String): TelegramProxy {
            val uri =
                try {
                    URI(entry)
                } catch (e: URISyntaxException) {
                    throw IllegalArgumentException("Некорректная запись прокси Telegram: ${entry.masked()}")
                }
            val type =
                when (uri.scheme?.lowercase()) {
                    "http" -> TelegramProxyType.HTTP
                    "socks5" -> TelegramProxyType.SOCKS5
                    else -> throw IllegalArgumentException("Неизвестный тип прокси Telegram: ${entry.masked()}")
                }
            val host = uri.host
            if (host.isNullOrBlank() || uri.port <= 0) {
                throw IllegalArgumentException("В записи прокси Telegram нет хоста или порта: ${entry.masked()}")
            }
            val credentials =
                uri.rawUserInfo?.let { info ->
                    val username = info.substringBefore(':').decoded()
                    val password = info.substringAfter(':', "").decoded()
                    ProxyCredentials(username, password)
                }
            return TelegramProxy(type, host, uri.port, credentials)
        }

        /** Декодирует percent-encoding в логине или пароле. */
        private fun String.decoded(): String = java.net.URLDecoder.decode(this, Charsets.UTF_8)

        /** Запись прокси без пароля (до последней `@`: в пароле может быть `@`) — для сообщений об ошибке. */
        private fun String.masked(): String = replace(Regex("//([^:/@]*):.*@"), "//$1:***@")
    }
}
