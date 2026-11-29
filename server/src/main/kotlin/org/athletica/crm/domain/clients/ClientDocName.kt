package org.athletica.crm.domain.clients

import arrow.core.raise.context.Raise
import arrow.core.raise.context.raise
import org.athletica.crm.core.Lang
import org.athletica.crm.core.RequestContext
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.i18n.Messages

/**
 * Название документа клиента: без пробелов по краям, непустое и не длиннее [MAX_LENGTH] символов.
 * Конструктор приватный: из пользовательского ввода название создаётся только через [from].
 */
@JvmInline
value class ClientDocName private constructor(val value: String) {
    override fun toString(): String = value

    companion object {
        /** Наибольшая длина названия в символах — размер колонки `client_docs.name`. */
        const val MAX_LENGTH = 255

        /**
         * Название из [raw] без пробелов по краям. Поднимает `DOC_NAME_REQUIRED`, если оно пустое,
         * и `DOC_NAME_TOO_LONG`, если длиннее [MAX_LENGTH]; сообщения — на языке [lang].
         */
        context(raise: Raise<AppError>)
        fun from(raw: String, lang: Lang): ClientDocName {
            val trimmed = raw.trim()
            if (trimmed.isEmpty()) {
                raise(CommonDomainError("DOC_NAME_REQUIRED", Messages.ClientDocNameRequired.localize(lang)))
            }
            if (trimmed.length > MAX_LENGTH) {
                raise(CommonDomainError("DOC_NAME_TOO_LONG", Messages.ClientDocNameTooLong.localize(lang, MAX_LENGTH)))
            }
            return ClientDocName(trimmed)
        }

        /** Название из [raw], как [from] с языком текущего запроса. */
        context(ctx: RequestContext, raise: Raise<AppError>)
        fun from(raw: String): ClientDocName = from(raw, ctx.lang)

        /** Название из колонки БД [value]: туда оно попадает только через [from], поэтому повторно не проверяется. */
        internal fun fromDb(value: String): ClientDocName = ClientDocName(value)
    }
}
