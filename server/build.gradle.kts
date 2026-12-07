plugins {
    alias(libs.plugins.kotlinJvm)
    alias(libs.plugins.kotlinSerialization)
    alias(libs.plugins.ktor)
    alias(libs.plugins.ktlint)
    // фиксирует версию shadow, которую подтягивает плагин ktor
    alias(libs.plugins.shadow) apply false
    application
}

ktlint {
    version.set("1.6.0")
    filter {
        include("**/src/**")
        // вывод typespec-эмиттеров: стиль задаёт эмиттер
        exclude { it.file.path.contains("/api/generated/") }
    }
}

tasks.withType<org.jetbrains.kotlin.gradle.tasks.KotlinCompilationTask<*>>().configureEach {
    compilerOptions {
        freeCompilerArgs.add("-opt-in=kotlin.uuid.ExperimentalUuidApi")
    }
}

kotlin {
    jvmToolchain(25)
}

// Справка `help/` и политика кабинета `client-app/` переехали к Rust-серверу (openspec rust-server-migration, 12.3);
// в classpath они под прежними путями. Образ собирается с именованным контекстом `rs-resources` (server/Dockerfile).
sourceSets.main {
    resources.srcDir("../server-rs/resources")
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

tasks.named<Test>("test") {
    // Тесты совместимости читают эталоны Rust из ../server-rs: без явного входа кэш сборки не видит их правок.
    inputs
        .dir("../server-rs/crates/domain/testdata")
        .withPropertyName("rustGoldens")
        .withPathSensitivity(PathSensitivity.RELATIVE)
}
