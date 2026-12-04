package org.athletica.cabinet.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp

/** Блок документа: заголовок, абзац или список. */
sealed interface MarkdownBlock {
    /** Заголовок `#` ([level] 1) или `##` ([level] 2) с текстом [text]. */
    data class Heading(
        val level: Int,
        val text: String,
    ) : MarkdownBlock

    /** Абзац [text]. */
    data class Paragraph(
        val text: String,
    ) : MarkdownBlock

    /** Список [items]. */
    data class Bullets(
        val items: List<String>,
    ) : MarkdownBlock
}

/**
 * Блоки markdown-текста [text] в подмножестве, которого хватает политике: `#` и `##` — заголовки,
 * строки `- ` подряд — список, остальные строки до пустой — абзац. Порт `ui/Markdown.tsx` веба.
 */
fun markdownBlocks(text: String): List<MarkdownBlock> {
    val result = mutableListOf<MarkdownBlock>()
    val paragraph = mutableListOf<String>()
    val list = mutableListOf<String>()
    val flush = {
        if (paragraph.isNotEmpty()) {
            result += MarkdownBlock.Paragraph(paragraph.joinToString(" "))
            paragraph.clear()
        }
        if (list.isNotEmpty()) {
            result += MarkdownBlock.Bullets(list.toList())
            list.clear()
        }
    }
    text.split("\n").map { it.trim() }.forEach { line ->
        when {
            line.startsWith("## ") -> {
                flush()
                result += MarkdownBlock.Heading(2, line.removePrefix("## "))
            }
            line.startsWith("# ") -> {
                flush()
                result += MarkdownBlock.Heading(1, line.removePrefix("# "))
            }
            line.startsWith("- ") -> {
                if (paragraph.isNotEmpty()) {
                    flush()
                }
                list += line.removePrefix("- ")
            }
            line.isEmpty() -> flush()
            else -> {
                if (list.isNotEmpty()) {
                    flush()
                }
                paragraph += line
            }
        }
    }
    flush()
    return result
}

/** Строка [text] с `**жирным**`; остальное — текст как есть, HTML не исполняется. */
fun inlineMarkdown(text: String): AnnotatedString =
    buildAnnotatedString {
        text.split("**").forEachIndexed { index, part ->
            if (index % 2 == 1) {
                withStyle(SpanStyle(fontWeight = FontWeight.Bold)) { append(part) }
            } else {
                append(part)
            }
        }
    }

/** Документ [text] в подмножестве markdown; разметка строится Compose-текстом, `WebView` не используется. */
@Composable
fun Markdown(text: String) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        markdownBlocks(text).forEach { block ->
            when (block) {
                is MarkdownBlock.Heading ->
                    Text(
                        inlineMarkdown(block.text),
                        style = if (block.level == 1) MaterialTheme.typography.titleLarge else MaterialTheme.typography.titleMedium,
                    )
                is MarkdownBlock.Paragraph -> Text(inlineMarkdown(block.text))
                is MarkdownBlock.Bullets -> block.items.forEach { Text(inlineMarkdown("•  $it")) }
            }
        }
    }
}
