package org.athletica.crm.routes

import io.ktor.http.IllegalHeaderValueException
import io.ktor.http.content.PartData
import io.ktor.http.content.forEachPart
import io.ktor.server.plugins.BadRequestException
import io.ktor.server.request.receiveMultipart
import io.ktor.server.routing.RoutingCall
import java.io.IOException

/**
 * Обходит части multipart-формы запроса, передавая каждую в [block]. Битая форма (нет boundary,
 * недопустимый заголовок части, обрыв тела) — [BadRequestException], то есть HTTP 400, а не 500. Ошибку
 * разбора заголовков части [io.ktor.http.cio.ParserException] парсер бросает из своей корутины мимо [block],
 * её у multipart-запроса переводит в 400 `StatusPages`.
 */
suspend fun RoutingCall.forEachMultipartPart(block: suspend (PartData) -> Unit) =
    try {
        receiveMultipart().forEachPart(block)
    } catch (e: IOException) {
        throw BadRequestException("Invalid multipart body", e)
    } catch (e: IllegalHeaderValueException) {
        throw BadRequestException("Invalid multipart body", e)
    }
