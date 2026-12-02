package com.example.api

import com.example.api.models.*
import io.ktor.server.routing.RoutingCall

interface DemoApis {
    val demo: DemoApi
}

interface DemoApi {
    suspend fun listPets(call: RoutingCall): List<Pet>
}
