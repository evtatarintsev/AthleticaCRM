package org.athletica.crm.domain.clientapp.codes

import org.athletica.crm.domain.clientcontacts.PhoneDigits

/**
 * Подтверждение номера входящим звонком: человек звонит с проверяемого номера на выданный номер.
 * Обращается к внешнему сервису, поэтому вызывается вне транзакции. Реализации — `infra.smsru` и [FakeCallCheck].
 */
interface CallCheck {
    /** Запускает проверку номера [phone]; [ip] — IP человека, чтобы в роуминге выдали обычный номер, а не 8-800. */
    suspend fun start(phone: PhoneDigits, ip: String?): CallCheckStart

    /** Статус проверки [checkId]. */
    suspend fun status(checkId: String): CallCheckStatus
}

/** Исход запуска проверки звонком. */
sealed interface CallCheckStart {
    /** Проверка [checkId] запущена: звонить на [callPhone] (цифры с кодом страны); [callPhoneHtml] — он же ссылкой от провайдера. */
    data class Started(val checkId: String, val callPhone: String, val callPhoneHtml: String?) : CallCheckStart

    /** Проверка не запущена; [reason] — причина для журнала и строки попытки. */
    data class Failed(val reason: String) : CallCheckStart
}

/** Статус проверки звонком. */
sealed interface CallCheckStatus {
    /** Звонка с проверяемого номера ещё не было. */
    data object Pending : CallCheckStatus

    /** Звонок состоялся: номер подтверждён. */
    data object Confirmed : CallCheckStatus

    /** Проверка истекла без звонка. */
    data object Expired : CallCheckStatus

    /** Провайдер не дал статуса; [reason] — причина. Не подтверждение. */
    data class Failed(val reason: String) : CallCheckStatus
}

/** Причина отказа в проверке номера не из России. */
const val CALL_REGION_NOT_SUPPORTED = "REGION_NOT_SUPPORTED"

/** Можно ли подтвердить номер звонком: только российские номера — +7, кроме +76 и +77 (Казахстан). */
val PhoneDigits.callCheckSupported: Boolean
    get() = value.length == 11 && value[0] == '7' && value[1] != '6' && value[1] != '7'
