package org.athletica.crm.domain.mail

import org.athletica.infra.mail.Email

interface Mailbox {
    suspend fun send(email: Email)
}
