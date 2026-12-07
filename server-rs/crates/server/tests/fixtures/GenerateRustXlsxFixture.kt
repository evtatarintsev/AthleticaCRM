package org.athletica.crm.assistant.imports

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.athletica.crm.core.errors.AppError
import org.dhatim.fastexcel.Workbook
import java.io.ByteArrayOutputStream
import java.io.File
import java.time.LocalDate
import java.time.LocalDateTime
import kotlin.test.Test

/**
 * Генератор `kotlin_assistant_xlsx/` — книги xlsx, записанные fastexcel, и строки, которые из них читает
 * `ImportFiles.table` Kotlin (`expected.json`). Книги — как в `ImportFilesTest` и `AssistantImportTest` плюс типовые
 * ячейки: логические, дробные и отрицательные числа, проценты, разделители разрядов, даты встроенным и
 * пользовательскими форматами, дата со временем, время, число-текст. Не входит в сборку: для перегенерации
 * скопировать в `server/src/test/kotlin/org/athletica/crm/assistant/imports/`, выполнить
 * `./gradlew test --tests "org.athletica.crm.assistant.imports.GenerateRustXlsxFixture"` в `server/` и удалить копию.
 */
class GenerateRustXlsxFixture {
    /** Книга из одного листа [name], ячейки которого задаёт [fill]. */
    private fun book(name: String, fill: (org.dhatim.fastexcel.Worksheet) -> Unit): ByteArray {
        val out = ByteArrayOutputStream()
        Workbook(out, "test", "1.0").use { workbook ->
            fill(workbook.newWorksheet(name))
            workbook.finish()
        }
        return out.toByteArray()
    }

    @Test
    fun generate() {
        val books =
            linkedMapOf(
                "import_files_test.xlsx" to
                    xlsx(
                        "Клиенты" to listOf(listOf("Список клиентов"), listOf(), listOf("ФИО", "Телефон", "Дата рождения"), listOf("Иванов Иван", 89091302211, LocalDate.of(2014, 3, 5))),
                        "Пустой" to listOf(),
                        "Тренеры" to listOf(listOf("Имя"), listOf("Петров")),
                    ),
                "assistant_import_test.xlsx" to
                    xlsx(
                        "Клиенты" to
                            listOf(
                                listOf("Список клиентов"),
                                listOf("ФИО", "Телефон", "Пол"),
                                listOf("Старый Клиент", 89091302211, "М"),
                                listOf("Иванова Мария", "89091302212", "ж"),
                                listOf("Петров Пётр", 89091302213, "м"),
                            ),
                    ),
                "typical_cells.xlsx" to
                    book("Типы") { sheet ->
                        val header = listOf("Логическое", "Число", "Формат", "Дата")
                        header.forEachIndexed { c, it -> sheet.value(0, c, it) }
                        sheet.value(1, 0, true)
                        sheet.value(2, 0, false)
                        listOf(1.5, 0.1, -3, 42, 12345.678, 1234567890123L, 0.000001, 100.0, -0.5).forEachIndexed { r, it -> sheet.value(r + 1, 1, it) }
                        val formats = listOf("0.00" to 3.5, "#,##0" to 1234567, "0%" to 0.25, "0.0%" to 0.125, "@" to 7, "# ?/?" to 0.5)
                        formats.forEachIndexed { r, (format, value) ->
                            sheet.value(r + 1, 2, value)
                            sheet.style(r + 1, 2).format(format).set()
                        }
                        val date = LocalDate.of(2012, 5, 4)
                        val dates = listOf("dd.mm.yyyy", "yyyy-mm-dd", "d mmm yyyy", "mm/dd/yy", "[\$-419]d mmmm yyyy", "dd.mm.yyyy hh:mm")
                        dates.forEachIndexed { r, format ->
                            sheet.value(r + 1, 3, date)
                            sheet.style(r + 1, 3).format(format).set()
                        }
                        sheet.value(7, 3, LocalDateTime.of(2012, 5, 4, 13, 45))
                        sheet.style(7, 3).format("dd.mm.yyyy hh:mm").set()
                        sheet.value(8, 3, 0.75)
                        sheet.style(8, 3).format("hh:mm").set()
                        sheet.value(9, 3, "  007 ")
                        sheet.value(10, 3, "   ")
                    },
            )
        val dir = File("../server-rs/crates/server/tests/fixtures/kotlin_assistant_xlsx")
        dir.mkdirs()
        val expected =
            buildJsonArray {
                books.forEach { (name, bytes) ->
                    File(dir, name).writeBytes(bytes)
                    add(
                        buildJsonObject {
                            put("file", name)
                            try {
                                val source = ImportFiles.table(Attachment(name, bytes, AttachmentKind.XLSX, "x"))
                                put("source", Json.encodeToJsonElement(ImportSource.serializer(), source))
                            } catch (e: AppError) {
                                put("error", JsonPrimitive(e.code))
                            }
                        },
                    )
                }
            }
        File(dir, "expected.json").writeText(Json { prettyPrint = true }.encodeToString(expected) + "\n")
    }
}
