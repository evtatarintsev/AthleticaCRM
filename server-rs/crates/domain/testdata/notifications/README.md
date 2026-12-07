# Содержимое уведомлений

Эталоны `notifications.content` каждого вида `NotificationContent`: колонку пишут и читают обе реализации, пока
раздел 6 и воркеры не переведены. Читают их оба теста формата: `notifications::tests` в Rust (запись совпадает с
эталоном и разбирается обратно) и `RustNotificationContentTest` в Kotlin (то же для kotlinx).
