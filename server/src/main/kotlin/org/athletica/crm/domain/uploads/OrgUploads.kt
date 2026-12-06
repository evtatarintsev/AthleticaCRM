package org.athletica.crm.domain.uploads

import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.UploadId
import org.athletica.crm.storage.Transaction

/**
 * Загружен ли файл [id] в организации [orgId]. Внешний ключ на `uploads` организацию не видит, поэтому
 * команды, принимающие идентификатор файла от клиента API, проверяют его этим запросом в своей транзакции.
 */
context(tr: Transaction)
internal suspend fun uploadInOrg(
    orgId: OrgId,
    id: UploadId,
): Boolean =
    tr.sql("SELECT 1 FROM uploads WHERE id = :id AND org_id = :orgId")
        .bind("id", id)
        .bind("orgId", orgId)
        .firstOrNull { 1 } != null
