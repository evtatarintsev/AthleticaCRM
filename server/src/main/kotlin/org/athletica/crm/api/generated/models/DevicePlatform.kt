package org.athletica.crm.api.generated.models

import kotlinx.serialization.*

@Serializable
enum class DevicePlatform {
    @SerialName("MACOS")
    MACOS,
    @SerialName("WINDOWS")
    WINDOWS,
    @SerialName("LINUX")
    LINUX,
    @SerialName("IOS")
    IOS,
    @SerialName("ANDROID")
    ANDROID,
    @SerialName("OTHER")
    OTHER,
}
