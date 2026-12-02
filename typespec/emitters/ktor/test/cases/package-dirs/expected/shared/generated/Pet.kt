package com.example.api.models

import kotlinx.serialization.*

@Serializable
data class Pet(
    @SerialName("name")
    val name: String,
)
