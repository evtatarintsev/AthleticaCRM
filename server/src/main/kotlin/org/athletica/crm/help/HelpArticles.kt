package org.athletica.crm.help

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import org.athletica.crm.core.Lang

/** Статья справки на одном языке. */
data class HelpArticle(
    /** Идентификатор статьи, общий для всех языков; совпадает с именем файла без `.md`. */
    val id: String,
    /** Заголовок — первая строка файла `# …` без решётки. */
    val title: String,
    /** Заголовок раздела оглавления, в который входит статья. */
    val section: String,
    /** Текст статьи в markdown без строки заголовка. */
    val markdown: String,
)

/** Раздел оглавления справки. */
data class HelpSection(
    /** Заголовок раздела. */
    val title: String,
    /** Статьи раздела в порядке показа. */
    val articles: List<HelpArticle>,
)

/**
 * Статьи справки для сотрудников из ресурсов `help/<lang>/`: оглавление `index.json` и файлы `<id>.md`.
 * Читает весь набор один раз при создании; если набор не целостный (нет оглавления или файла,
 * файл без заголовка, состав статей на языках различается), бросает исключение, и сервер не стартует.
 */
class HelpArticles {
    private val sections: Map<Lang, List<HelpSection>> = Lang.entries.associateWith { sections(it) }

    private val byId: Map<Lang, Map<String, HelpArticle>> =
        sections.mapValues { (_, list) -> list.flatMap { it.articles }.associateBy { it.id } }

    init {
        val reference = byId.getValue(Lang.default()).keys
        byId.forEach { (lang, articles) ->
            val missing = reference - articles.keys
            val extra = articles.keys - reference
            check(missing.isEmpty() && extra.isEmpty()) {
                "Справка ${lang.code}: нет статей $missing, лишние статьи $extra относительно ${Lang.default().code}"
            }
        }
    }

    /** Оглавление справки на языке [lang]: разделы со статьями в порядке показа. */
    fun contents(lang: Lang): List<HelpSection> = sections.getValue(lang)

    /** Статья [id] на языке [lang]; `null`, если такой статьи нет. */
    fun article(
        lang: Lang,
        id: String,
    ): HelpArticle? = byId.getValue(lang)[id]

    /** Разделы справки на языке [lang], прочитанные из ресурсов. */
    private fun sections(lang: Lang): List<HelpSection> {
        val index = Json.decodeFromString<List<IndexSection>>(resource("${lang.code}/index.json"))
        val ids = index.flatMap { it.articles }
        check(ids.size == ids.toSet().size) { "Справка ${lang.code}: статья повторяется в index.json" }
        return index.map { section ->
            HelpSection(section.title, section.articles.map { article(lang, it, section.title) })
        }
    }

    /** Статья [id] раздела [section] на языке [lang], прочитанная из ресурса. */
    private fun article(
        lang: Lang,
        id: String,
        section: String,
    ): HelpArticle {
        val text = resource("${lang.code}/$id.md")
        val heading = text.lineSequence().first()
        check(heading.startsWith("# ") && heading.length > 2) { "Справка ${lang.code}: статья $id не начинается с заголовка «# …»" }
        return HelpArticle(id, heading.removePrefix("# ").trim(), section, text.substringAfter('\n', "").trim())
    }

    /** Текст ресурса справки по пути [path] относительно `help/`. */
    private fun resource(path: String): String = checkNotNull(HelpArticles::class.java.getResource("/help/$path")) { "Справка: нет файла help/$path" }.readText()

    /** Раздел в `index.json`. */
    @Serializable
    private data class IndexSection(
        /** Заголовок раздела. */
        val title: String,
        /** Идентификаторы статей раздела в порядке показа. */
        val articles: List<String>,
    )
}
