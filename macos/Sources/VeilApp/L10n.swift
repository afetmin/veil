import Foundation

enum L10n {
    static let isChinese: Bool = {
        Locale.preferredLanguages.first?.lowercased().hasPrefix("zh") ?? false
    }()

    static func tr(_ zh: String, _ en: String) -> String {
        isChinese ? zh : en
    }
}
