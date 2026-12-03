package org.athletica.crm.api.generated

import io.ktor.server.plugins.*
import kotlinx.serialization.json.*

internal fun <T : Any> param(name: String, raw: String?, parse: (String) -> T?): T =
    optParam(name, raw ?: throw BadRequestException("Missing parameter $name"), parse)!!

internal fun <T : Any> optParam(name: String, raw: String?, parse: (String) -> T?): T? =
    raw?.let { parse(it) ?: throw BadRequestException("Invalid parameter $name") }

// enum and @kotlinType query/path/header values go through the type's serializer, as in JSON
internal inline fun <reified T> decodeJson(raw: String): T? =
    runCatching { Json.decodeFromJsonElement<T>(JsonPrimitive(raw)) }.getOrNull()
