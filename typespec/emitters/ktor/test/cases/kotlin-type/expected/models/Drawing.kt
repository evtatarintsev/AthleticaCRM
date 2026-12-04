package models

import com.example.shapes.Shape
import kotlinx.serialization.*

@Serializable
data class Drawing(
    @SerialName("shapes")
    val shapes: List<Shape>,
)
