package org.athletica.crm.admin

import com.github.ajalt.clikt.command.SuspendingNoOpCliktCommand
import com.github.ajalt.clikt.core.Context
import com.github.ajalt.clikt.core.subcommands
import io.ktor.server.netty.EngineMain
import io.ktor.util.logging.KtorSimpleLogger
import kotlin.system.exitProcess

private val logger = KtorSimpleLogger("org.athletica.crm.admin.AthleticaCommand")

/**
 * Корневая команда приложения: выбирает режим работы по подкоманде.
 * Регистрирует контейнер административных зависимостей в контексте — подключение к БД
 * открывается только тогда, когда к нему обращается административная команда.
 * [adminDi] — способ получить контейнер административных зависимостей.
 */
class AthleticaCommand(
    private val adminDi: () -> AdminDi,
) : SuspendingNoOpCliktCommand(name = "athletica") {
    override fun help(context: Context): String = "AthleticaCRM: веб-сервер и административные команды"

    override suspend fun run() {
        currentContext.findOrSetObject(defaultValue = adminDi)
    }
}

/**
 * Собирает дерево команд приложения.
 * [adminDi] — контейнер зависимостей административных команд,
 * [startServer] — запуск веб-сервера.
 */
fun athleticaCommand(
    adminDi: () -> AdminDi = { AdminDi.fromEnv() },
    startServer: () -> Unit = { serve() },
): AthleticaCommand =
    AthleticaCommand(adminDi)
        .subcommands(
            ServeCommand(startServer),
            AdminCommand()
                .subcommands(
                    OrgCommand()
                        .subcommands(
                            FindCommand(),
                            CreditCommand(),
                            DebitCommand(),
                            SeedCommand(),
                        ),
                    UserCommand()
                        .subcommands(
                            ResetPasswordCommand(),
                        ),
                    EventsCommand()
                        .subcommands(
                            RetryFailedCommand(),
                        ),
                ),
        )

/**
 * Запускает веб-сервер Ktor. Ошибку запуска (недоступны БД, MinIO и т.п.) пишет в лог и
 * завершает процесс: иначе её перехватывает обработчик Sentry, а его потоки не дают JVM выйти.
 */
private fun serve() {
    runCatching { EngineMain.main(emptyArray()) }
        .onFailure {
            logger.error("Сервер не запустился", it)
            exitProcess(1)
        }
}
