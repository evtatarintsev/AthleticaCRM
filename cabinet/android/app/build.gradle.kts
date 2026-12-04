plugins {
    alias(libs.plugins.androidApplication)
    alias(libs.plugins.kotlinCompose)
    alias(libs.plugins.kotlinSerialization)
    alias(libs.plugins.ktlint)
}

/** Адрес API: gradle-свойство `athletica.cabinet.apiUrl`, иначе [default]. */
fun apiUrl(default: String) = "\"${providers.gradleProperty("athletica.cabinet.apiUrl").getOrElse(default)}\""

android {
    namespace = "org.athletica.cabinet"
    compileSdk {
        version = release(37) { minorApiLevel = 1 }
    }
    defaultConfig {
        applicationId = "org.athletica.cabinet"
        minSdk = 26
        targetSdk = 37
        versionCode = 1
        versionName = "0.1.0"
    }
    buildTypes {
        debug {
            // локальный Ktor с эмулятора; cleartext к нему разрешён только в debug-манифесте
            buildConfigField("String", "API_URL", apiUrl("http://10.0.2.2:8080/api/"))
        }
        release {
            buildConfigField("String", "API_URL", apiUrl("https://clients.athletictools.ru/api/"))
        }
    }
    buildFeatures {
        buildConfig = true
        compose = true
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    testOptions {
        unitTests.isReturnDefaultValues = true
    }
}

ktlint {
    version.set("1.6.0")
    android.set(true)
    filter {
        include("**/src/**")
        // вывод typespec-эмиттера: стиль задаёт эмиттер
        exclude { it.file.path.contains("/api/generated/") }
    }
}

dependencies {
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.foundation)
    implementation(libs.compose.material3)
    implementation(libs.compose.icons)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.core)
    implementation(libs.androidx.datastore.preferences)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.navigation.compose)
    implementation(libs.kotlinx.datetime)
    implementation(libs.kotlinx.serialization.json)
    implementation(libs.ktor.client.auth)
    implementation(libs.ktor.client.contentNegotiation)
    implementation(libs.ktor.client.okhttp)
    implementation(libs.ktor.serializationKotlinxJson)

    testImplementation(libs.kotlin.testJunit)
    testImplementation(libs.kotlinx.coroutines.test)
    testImplementation(libs.ktor.client.mock)
}
