import SwiftUI

/// Палитра `client-app-style` — переменные `cabinet/web/src/styles.css`.
enum Palette {
    /// Морской цвет: кнопки, активный пункт меню.
    static let accent = Color(hex: 0x0E7490)
    /// Тёмный морской: конец перехода карточки занятия, текст на светлом морском.
    static let accentDark = Color(hex: 0x0B5568)
    /// Светлый морской: начало перехода карточки занятия.
    static let accentLight = Color(hex: 0x1590B0)
    /// Светлый морской: фон отметок.
    static let accentSoft = Color(hex: 0xDBF1F7)
    /// Молочный фон экрана.
    static let background = Color(hex: 0xF6F3EE)
    /// Белые карточки.
    static let surface = Color.white
    /// Основной текст.
    static let text = Color(hex: 0x0F172A)
    /// Второстепенный текст.
    static let muted = Color(hex: 0x5B6472)
    /// Разделители.
    static let line = Color(hex: 0xF0ECE6)
    /// Долг, отмена, удаление.
    static let danger = Color(hex: 0xB42318)
    /// Фон красной метки.
    static let dangerSoft = Color(hex: 0xFDE2DF)
    /// Фон жёлтой метки.
    static let warningSoft = Color(hex: 0xFEF0C7)
    /// Текст жёлтой метки.
    static let warningText = Color(hex: 0x7A4B00)
    /// Фон нейтральной метки.
    static let neutralSoft = Color(hex: 0xEEF0F2)
    /// Рамка нижнего меню.
    static let barBorder = Color(hex: 0xD9D2C6)
    /// Переход карточки ближайшего занятия: от светлого морского к тёмному.
    static let accentGradient = LinearGradient(
        colors: [accentLight, accentDark], startPoint: .topLeading, endPoint: .bottomTrailing)
}

extension Color {
    /// Цвет из шестнадцатеричного `0xRRGGBB` [hex].
    init(hex: UInt32) {
        self.init(
            red: Double((hex >> 16) & 0xFF) / 255,
            green: Double((hex >> 8) & 0xFF) / 255,
            blue: Double(hex & 0xFF) / 255)
    }
}

/// Белая карточка с круглыми углами и мягкой тенью, без рамки.
struct CardModifier: ViewModifier {
    /// Карточка вокруг [content].
    func body(content: Content) -> some View {
        content
            .padding(20)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Palette.surface, in: RoundedRectangle(cornerRadius: 28, style: .continuous))
            .shadow(color: Palette.text.opacity(0.08), radius: 12, y: 8)
    }
}

extension View {
    /// Вид в белой карточке `client-app-style`.
    func card() -> some View {
        modifier(CardModifier())
    }
}

/// Главная кнопка экрана: морская «таблетка» с белым текстом.
struct PrimaryButtonStyle: ButtonStyle {
    /// Кнопка с подписью [configuration]; нажатая и выключенная — приглушённые.
    func makeBody(configuration: Configuration) -> some View {
        PrimaryButton(configuration: configuration)
    }

    /// Вид кнопки: учитывает `isEnabled` окружения.
    private struct PrimaryButton: View {
        let configuration: ButtonStyleConfiguration
        @Environment(\.isEnabled) private var isEnabled

        var body: some View {
            configuration.label
                .font(.body.weight(.semibold))
                .foregroundStyle(.white)
                .padding(.vertical, 14)
                .padding(.horizontal, 24)
                .frame(maxWidth: .infinity)
                .background(
                    configuration.isPressed ? Palette.accentDark : Palette.accent, in: Capsule()
                )
                .opacity(isEnabled ? 1 : 0.5)
        }
    }
}

/// Второстепенная кнопка: светлая морская «таблетка» с тёмным морским текстом.
struct SecondaryButtonStyle: ButtonStyle {
    /// Кнопка с подписью [configuration].
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.body.weight(.semibold))
            .foregroundStyle(Palette.accentDark)
            .padding(.vertical, 12)
            .padding(.horizontal, 20)
            .background(Palette.accentSoft, in: Capsule())
            .opacity(configuration.isPressed ? 0.7 : 1)
    }
}

extension ButtonStyle where Self == PrimaryButtonStyle {
    /// Главная кнопка экрана.
    static var primary: PrimaryButtonStyle { PrimaryButtonStyle() }
}

extension ButtonStyle where Self == SecondaryButtonStyle {
    /// Второстепенная кнопка.
    static var secondary: SecondaryButtonStyle { SecondaryButtonStyle() }
}
