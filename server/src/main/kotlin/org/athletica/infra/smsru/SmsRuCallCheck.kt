package org.athletica.infra.smsru

import org.athletica.crm.domain.clientapp.codes.CALL_REGION_NOT_SUPPORTED
import org.athletica.crm.domain.clientapp.codes.CallCheck
import org.athletica.crm.domain.clientapp.codes.CallCheckStart
import org.athletica.crm.domain.clientapp.codes.CallCheckStatus
import org.athletica.crm.domain.clientapp.codes.callCheckSupported
import org.athletica.crm.domain.clientcontacts.PhoneDigits

/** [CallCheck] через sms.ru [api]: номера не из России не отправляются в sms.ru вовсе. */
class SmsRuCallCheck(private val api: SmsRuApi) : CallCheck {
    override suspend fun start(phone: PhoneDigits, ip: String?): CallCheckStart =
        if (phone.callCheckSupported) {
            api.add(phone, ip)
        } else {
            CallCheckStart.Failed(CALL_REGION_NOT_SUPPORTED)
        }

    override suspend fun status(checkId: String): CallCheckStatus = api.status(checkId)
}
