package org.athletica.crm.help

import org.athletica.crm.core.Lang
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Целостность набора статей справки: оглавление, файлы, переводы и ссылки между статьями. */
class HelpArticlesTest {
    private val help = HelpArticles()

    @Test
    fun `каждая статья оглавления читается с заголовком и текстом`() {
        Lang.entries.forEach { lang ->
            val articles = help.contents(lang).flatMap { it.articles }
            assertTrue(articles.isNotEmpty(), "Справка ${lang.code} пуста")
            articles.forEach {
                assertTrue(it.title.isNotBlank(), "Справка ${lang.code}: у статьи ${it.id} нет заголовка")
                assertTrue(it.markdown.isNotBlank(), "Справка ${lang.code}: у статьи ${it.id} нет текста")
                assertEquals(it, help.article(lang, it.id))
            }
        }
    }

    @Test
    fun `каждый файл статьи входит в оглавление`() {
        Lang.entries.forEach { lang ->
            val files =
                File("../server-rs/resources/help/${lang.code}")
                    .listFiles { file -> file.extension == "md" }
                    .orEmpty()
                    .map { it.nameWithoutExtension }
                    .toSet()
            val listed = help.contents(lang).flatMap { section -> section.articles.map { it.id } }.toSet()
            assertEquals(emptySet(), files - listed, "Справка ${lang.code}: статьи не попали в index.json")
        }
    }

    @Test
    fun `на всех языках одинаковый набор статей`() {
        val reference = ids(Lang.default())
        Lang.entries.forEach { assertEquals(reference, ids(it), "Справка ${it.code}: состав статей отличается от ${Lang.default().code}") }
    }

    @Test
    fun `ссылки между статьями ведут на существующие статьи`() {
        val link = Regex("""\]\(/help/([^)\s#?]+)""")
        Lang.entries.forEach { lang ->
            help.contents(lang).flatMap { it.articles }.forEach { article ->
                link.findAll(article.markdown).map { it.groupValues[1] }.forEach {
                    assertTrue(help.article(lang, it) != null, "Справка ${lang.code}: статья ${article.id} ссылается на /help/$it, которой нет")
                }
            }
        }
    }

    @Test
    fun `статья не длиннее 6000 символов — помещается во вход ассистента`() {
        Lang.entries.forEach { lang ->
            help.contents(lang).flatMap { it.articles }.forEach {
                assertTrue(it.markdown.length <= 6000, "Справка ${lang.code}: статья ${it.id} длиннее 6000 символов (${it.markdown.length}), разделите её")
            }
        }
    }

    @Test
    fun `неизвестная статья — null`() {
        assertNull(help.article(Lang.RU, "no-such-article"))
    }

    /** Идентификаторы статей оглавления на языке [lang]. */
    private fun ids(lang: Lang) = help.contents(lang).flatMap { section -> section.articles.map { it.id } }.toSet()
}
