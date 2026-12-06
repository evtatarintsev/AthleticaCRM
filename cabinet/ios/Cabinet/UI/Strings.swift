import Foundation

/// Строка словаря `Localizable.xcstrings` по ключу [key] (ключи — как в `cabinet/web/src/i18n/ru.ts`)
/// с параметрами [args] в порядке их появления в русской строке; число `count` выбирает форму множественного числа.
func tr(_ key: String, _ args: any CVarArg...) -> String {
    let format = Bundle.main.localizedString(forKey: key, value: nil, table: nil)
    return args.isEmpty ? format : String(format: format, locale: Locale.current, arguments: args)
}
