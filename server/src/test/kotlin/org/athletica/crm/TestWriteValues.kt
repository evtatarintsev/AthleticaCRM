package org.athletica.crm

import org.athletica.crm.core.Lang
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.PositiveInt
import org.athletica.crm.domain.clients.ClientDocName

internal fun testName(value: String): NonBlankName = NonBlankName.from(value)

internal fun testPositiveInt(value: Int): PositiveInt = PositiveInt.from(value)

internal fun testDocName(value: String): ClientDocName = ClientDocName.from(value, Lang.RU)
