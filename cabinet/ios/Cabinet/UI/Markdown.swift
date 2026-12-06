import SwiftUI

/// Блок документа: заголовок, абзац или список.
enum MarkdownBlock: Equatable, Sendable {
    /// Заголовок `#` (уровень 1) или `##` (уровень 2) с текстом.
    case heading(level: Int, text: String)
    /// Абзац.
    case paragraph(String)
    /// Список пунктов.
    case bullets([String])
}

/// Блоки markdown-текста [text] в подмножестве, которого хватает политике: `#` и `##` — заголовки,
/// строки `- ` подряд — список, остальные строки до пустой — абзац. Порт `ui/Markdown.tsx` веба.
func markdownBlocks(_ text: String) -> [MarkdownBlock] {
    var result: [MarkdownBlock] = []
    var paragraph: [String] = []
    var list: [String] = []
    func flush() {
        if !paragraph.isEmpty {
            result.append(.paragraph(paragraph.joined(separator: " ")))
            paragraph = []
        }
        if !list.isEmpty {
            result.append(.bullets(list))
            list = []
        }
    }
    text.split(separator: "\n", omittingEmptySubsequences: false)
        .map { $0.trimmingCharacters(in: .whitespaces) }
        .forEach { line in
            if line.hasPrefix("## ") {
                flush()
                result.append(.heading(level: 2, text: String(line.dropFirst(3))))
            } else if line.hasPrefix("# ") {
                flush()
                result.append(.heading(level: 1, text: String(line.dropFirst(2))))
            } else if line.hasPrefix("- ") {
                if !paragraph.isEmpty {
                    flush()
                }
                list.append(String(line.dropFirst(2)))
            } else if line.isEmpty {
                flush()
            } else {
                if !list.isEmpty {
                    flush()
                }
                paragraph.append(line)
            }
        }
    flush()
    return result
}

/// Строка [text] с `**жирным**`; остальное — текст как есть, HTML не исполняется.
func inlineMarkdown(_ text: String) -> AttributedString {
    var result = AttributedString()
    text.components(separatedBy: "**").enumerated().forEach { index, part in
        var piece = AttributedString(part)
        if index % 2 == 1 {
            piece.inlinePresentationIntent = .stronglyEmphasized
        }
        result += piece
    }
    return result
}

/// Документ [text] в подмножестве markdown; разметка строится `Text`, без `WKWebView` и HTML.
struct MarkdownView: View {
    let text: String

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            ForEach(Array(markdownBlocks(text).enumerated()), id: \.offset) { _, block in
                switch block {
                case .heading(let level, let text):
                    Text(inlineMarkdown(text))
                        .font(level == 1 ? .title2.bold() : .headline)
                        .accessibilityAddTraits(.isHeader)
                case .paragraph(let text):
                    Text(inlineMarkdown(text))
                case .bullets(let items):
                    ForEach(Array(items.enumerated()), id: \.offset) { _, item in
                        Text(inlineMarkdown("•  " + item))
                    }
                }
            }
        }
        .foregroundStyle(Palette.text)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}
