package org.athletica.crm.domain.clientapp

/** Настройки кабинета клиента из `clientApp` в `application.conf`. */
data class ClientAppConfig(
    /** Адрес кабинета для ссылок в приглашениях (`CABINET_PUBLIC_URL`). */
    val publicUrl: String,
    /** Текущая версия условий использования и политики обработки ПД; смена требует принять их заново. */
    val termsVersion: String,
    /** Ставить ли cookie кабинета с `Secure`: выключается только в режиме разработки по HTTP. */
    val secureCookies: Boolean,
    /** Текст политики обработки персональных данных в markdown; читается из ресурсов один раз при старте. */
    val privacyPolicy: String = resource(PRIVACY_POLICY),
) {
    private companion object {
        /** Путь к политике обработки персональных данных в classpath. */
        const val PRIVACY_POLICY = "/client-app/privacy-policy.md"

        /** Текст ресурса [path]; нет файла — ошибка старта сервера. */
        fun resource(path: String): String = checkNotNull(ClientAppConfig::class.java.getResource(path)) { "Нет ресурса $path" }.readText()
    }
}
