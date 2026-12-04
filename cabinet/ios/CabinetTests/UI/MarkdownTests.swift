import Foundation
import Testing

@testable import Cabinet

/// Тесты разбора Markdown — повторяют `ui/Markdown.test.tsx` веба.
struct MarkdownTests {
    @Test func headingsParagraphsListAndBold() {
        let text = [
            "# Политика",
            "",
            "Первая строка",
            "вторая строка абзаца.",
            "- пункт **важный**",
            "- второй пункт",
            "## Раздел",
            "Текст.",
        ].joined(separator: "\n")

        #expect(
            markdownBlocks(text) == [
                .heading(level: 1, text: "Политика"),
                .paragraph("Первая строка вторая строка абзаца."),
                .bullets(["пункт **важный**", "второй пункт"]),
                .heading(level: 2, text: "Раздел"),
                .paragraph("Текст."),
            ])
        let item = inlineMarkdown("пункт **важный**")
        #expect(String(item.characters) == "пункт важный")
        let bold = item.runs.filter { $0.inlinePresentationIntent == .stronglyEmphasized }
        #expect(bold.map { String(item[$0.range].characters) } == ["важный"])
    }

    @Test func htmlIsText() {
        let html = "<img src=\"x\" onerror=\"alert(1)\">"
        #expect(markdownBlocks(html) == [.paragraph(html)])
        #expect(String(inlineMarkdown(html).characters) == html)
    }
}
