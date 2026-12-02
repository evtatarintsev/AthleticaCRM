plugins {
    alias(libs.plugins.kotlinJvm)
    alias(libs.plugins.kotlinSerialization)
    alias(libs.plugins.ktor)
    application
}

kotlin {
    jvmToolchain(25)
}

group = "org.athletica.crm"
version = "1.0.0"
application {
    mainClass.set("org.athletica.crm.ApplicationKt")

    val isDevelopment: Boolean = project.ext.has("development")
    applicationDefaultJvmArgs = listOf("-Dio.ktor.development=$isDevelopment")
}

dependencies {
    implementation(libs.clikt)
    implementation(libs.logback)
    implementation(libs.ktor.server.core)
    implementation(libs.ktor.server.auth)
    implementation(libs.ktor.server.auth.jwt)
    implementation(libs.ktor.server.contentNegotiation)
    implementation(libs.ktor.serializationKotlinxJson)
    implementation(libs.ktor.server.cors)
    implementation(libs.ktor.server.statusPages)
    implementation(libs.ktor.server.callLogging)
    implementation(libs.ktor.server.netty)
    implementation(libs.liquibase.core)
    implementation(libs.postgresql.jdbc)
    implementation(libs.r2dbc.postgresql)
    implementation(libs.r2dbc.pool)
    implementation(libs.kotlinx.coroutines.reactive)
    implementation(libs.kotlinx.datetime)
    implementation(libs.bouncycastle)
    implementation(libs.minio)
    implementation(libs.angus.mail)
    implementation(libs.sentry.logback)
    implementation(libs.ktor.client.core)
    implementation(libs.ktor.client.cio)
    implementation(libs.ktor.client.okhttp)
    implementation(libs.ktor.client.contentNegotiation)
    implementation(libs.commons.csv)
    implementation(libs.fastexcel.reader)
    implementation(libs.fastexcel.writer)
    implementation(libs.koog.agents.core)
    implementation(libs.koog.http)
    implementation(libs.koog.openai)
    implementation(libs.koog.deepseek)
    implementation(libs.koog.anthropic)
    implementation(libs.koog.openrouter)
    testImplementation(libs.ktor.server.testHost)
    testImplementation(libs.ktor.client.mock)
    testImplementation(libs.kotlin.testJunit)
    testImplementation(libs.testcontainers.postgresql)
    testImplementation(libs.kotlinx.coroutines.test)
}

tasks.named<Jar>("shadowJar") {
    archiveFileName.set("athletica.jar")
    manifest {
        attributes("Enable-Native-Access" to "ALL-UNNAMED")
    }
}
