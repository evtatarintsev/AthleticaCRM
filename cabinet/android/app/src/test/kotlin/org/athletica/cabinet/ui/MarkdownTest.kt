package org.athletica.cabinet.ui

import androidx.compose.ui.text.font.FontWeight
import kotlin.test.Test
import kotlin.test.assertEquals

/** Повторяет `ui/Markdown.test.tsx` веба. */
class MarkdownTest {
    @Test
    fun `заголовки, абзацы, список и жирный`() {
        val blocks =
            markdownBlocks(
                listOf("# Политика", "", "Первая строка", "вторая строка абзаца.", "- пункт **важный**", "- второй пункт", "## Раздел", "Текст.")
                    .joinToString("\n"),
            )

        assertEquals(
            listOf(
                MarkdownBlock.Heading(1, "Политика"),
                MarkdownBlock.Paragraph("Первая строка вторая строка абзаца."),
                MarkdownBlock.Bullets(listOf("пункт **важный**", "второй пункт")),
                MarkdownBlock.Heading(2, "Раздел"),
                MarkdownBlock.Paragraph("Текст."),
            ),
            blocks,
        )
        val bold = inlineMarkdown("пункт **важный**")
        assertEquals("пункт важный", bold.text)
        val span = bold.spanStyles.single()
        assertEquals(FontWeight.Bold, span.item.fontWeight)
        assertEquals("важный", bold.text.substring(span.start, span.end))
    }

    @Test
    fun `HTML показывается текстом`() {
        val html = """<img src="x" onerror="alert(1)">"""

        assertEquals(listOf(MarkdownBlock.Paragraph(html)), markdownBlocks(html))
        assertEquals(html, inlineMarkdown(html).text)
    }
}
