package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import org.athletica.crm.api.generated.ClientNotesApi
import org.athletica.crm.api.generated.models.AddClientNoteRequest
import org.athletica.crm.api.generated.models.ClientNoteSchema
import org.athletica.crm.api.generated.models.ClientNotesListResponse
import org.athletica.crm.api.generated.models.DeleteClientNoteRequest
import org.athletica.crm.api.generated.models.EditClientNoteRequest
import org.athletica.crm.api.generated.models.PerformedBy
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.toEmployeeId
import org.athletica.crm.domain.clientnotes.ClientNote
import org.athletica.crm.domain.clientnotes.ClientNotes
import org.athletica.crm.storage.Database
import org.athletica.crm.storage.Transaction
import org.athletica.crm.storage.asString
import org.athletica.crm.storage.asUuid

/** Реализация [ClientNotesApi]: заметки о клиенте; каждое действие отвечает актуальным списком. */
context(db: Database)
fun clientNotesApi(notes: ClientNotes): ClientNotesApi =
    object : ClientNotesApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun list(call: RoutingCall, clientId: ClientId): ClientNotesListResponse = db.transaction { listResponseFor(notes, clientId) }

        context(ctx: EmployeeRequestContext)
        override suspend fun add(call: RoutingCall, body: AddClientNoteRequest): ClientNotesListResponse =
            db.transaction {
                notes.add(body.clientId, body.text)
                listResponseFor(notes, body.clientId)
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun edit(call: RoutingCall, body: EditClientNoteRequest): ClientNotesListResponse =
            db.transaction {
                val updated = notes.byId(body.noteId).withText(body.text)
                updated.save()
                listResponseFor(notes, updated.clientId)
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun delete(call: RoutingCall, body: DeleteClientNoteRequest): ClientNotesListResponse =
            db.transaction {
                val note = notes.byId(body.noteId)
                note.delete()
                listResponseFor(notes, note.clientId)
            }
    }

/**
 * Загружает актуальный список заметок клиента и обогащает их именами авторов.
 * Имя сотрудника собирается на слое routes/projection, в домене хранится только идентификатор.
 */
context(ctx: EmployeeRequestContext, tr: Transaction)
private suspend fun listResponseFor(
    notes: ClientNotes,
    clientId: ClientId,
): ClientNotesListResponse {
    val notesList = notes.list(clientId)
    val authorNames = tr.loadEmployeeNames(notesList.map { it.authorId }.toSet())
    return ClientNotesListResponse(
        notes = notesList.map { it.toSchema(authorNames) },
    )
}

/** Загружает имена сотрудников по набору идентификаторов одной выборкой. */
private suspend fun Transaction.loadEmployeeNames(ids: Set<EmployeeId>): Map<EmployeeId, String> {
    if (ids.isEmpty()) {
        return emptyMap()
    }
    return sql("SELECT id, name FROM employees WHERE id = ANY(:ids)")
        .bind("ids", ids.toList())
        .list { row ->
            val id = row.asUuid("id").toEmployeeId()
            val name = row.asString("name")
            id to name
        }
        .toMap()
}

private fun ClientNote.toSchema(authorNames: Map<EmployeeId, String>): ClientNoteSchema =
    ClientNoteSchema(
        id = id,
        text = text,
        author = PerformedBy(id = authorId.value, name = authorNames[authorId] ?: ""),
        createdAt = createdAt,
        updatedAt = updatedAt,
    )
