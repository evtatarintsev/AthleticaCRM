import Testing

@testable import Cabinet

/// Тесты словаря: ключи веба находятся в `Localizable.xcstrings`, параметры подставляются.
struct StringsTests {
    @Test func keyIsTranslated() {
        #expect(tr("app.retry") != "app.retry")
    }

    @Test func argumentsAreSubstituted() {
        #expect(tr("signIn.codeSent", "+7 900 000-00-00").contains("+7 900 000-00-00"))
        #expect(tr("invitations.clients", 3).contains("3"))
    }
}
