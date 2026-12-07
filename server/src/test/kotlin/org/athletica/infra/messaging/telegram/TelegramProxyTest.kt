package org.athletica.infra.messaging.telegram

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** Тесты разбора списка прокси [TelegramProxy.parseList]. */
class TelegramProxyTest {
    @Test
    fun `пустая строка — прямой доступ`() {
        assertEquals(emptyList(), TelegramProxy.parseList("  "))
    }

    @Test
    fun `http-прокси без логина`() {
        val proxies = TelegramProxy.parseList("http://proxy.local:3128")

        assertEquals(listOf(TelegramProxy(TelegramProxyType.HTTP, "proxy.local", 3128, null)), proxies)
    }

    @Test
    fun `socks5 с логином и паролем и несколько записей`() {
        val proxies =
            TelegramProxy.parseList("socks5://user:p%40ss@10.0.0.1:1080, http://h2:8080")

        assertEquals(
            listOf(
                TelegramProxy(TelegramProxyType.SOCKS5, "10.0.0.1", 1080, ProxyCredentials("user", "p@ss")),
                TelegramProxy(TelegramProxyType.HTTP, "h2", 8080, null),
            ),
            proxies,
        )
    }

    @Test
    fun `мусор, неизвестная схема и запись без порта — ошибка без пароля в тексте`() {
        listOf("garbage", "ftp://h:21", "http://host", "socks5://u:secret@:1080", "socks5://u:top@secret@host").forEach { raw ->
            val error = assertFailsWith<IllegalArgumentException> { TelegramProxy.parseList(raw) }.message.orEmpty()
            assertTrue(error.isNotBlank())
            assertFalse(error.contains("secret"), error)
        }
    }
}
