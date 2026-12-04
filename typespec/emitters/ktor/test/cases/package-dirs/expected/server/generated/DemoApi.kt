package com.example.api

import com.example.api.models.*
import io.ktor.http.*
import io.ktor.server.request.*
import io.ktor.server.response.*
import io.ktor.server.routing.*

interface DemoApi {
    suspend fun listPets(call: RoutingCall): List<Pet>
}

// plugins (ContentNegotiation, StatusPages, auth) are installed by the application
fun Route.demoRoutes(api: DemoApi) {
    get("/pets") {
        val result = api.listPets(call)
        call.respond(result)
    }
}
