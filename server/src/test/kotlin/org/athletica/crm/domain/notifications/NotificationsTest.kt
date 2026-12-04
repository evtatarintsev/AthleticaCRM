package org.athletica.crm.domain.notifications

import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.runTest
import kotlinx.datetime.LocalDate
import org.athletica.crm.TestPostgres
import org.athletica.crm.core.Lang
import org.athletica.crm.core.entityids.BranchId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.GroupId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.UserId
import org.athletica.crm.core.money.Currency
import org.athletica.crm.domain.employees.EmployeePermission
import org.athletica.crm.employeeContext
import org.athletica.crm.storage.asLong
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.time.Clock

/** Тесты доменной сущности уведомлений [DbNotifications] / [DbNotification]. */
class NotificationsTest {
    private val orgId = OrgId.new()
    private val emp1 = EmployeeId.new()
    private val emp2 = EmployeeId.new()
    private val stranger = EmployeeId.new()

    private val notifications = DbNotifications(Clock.System)

    private val groupId = GroupId.new()

    private val content =
        GroupScheduleChanged(
            groupId = groupId,
            groupName = "Йога",
            effectiveFrom = LocalDate(2026, 10, 12),
            changedByName = "Сотрудник 1",
        )

    private fun ctx(employeeId: EmployeeId) =
        employeeContext(
            lang = Lang.RU,
            orgId = orgId,
            currency = Currency.RUB,
            userId = UserId.new(),
            branchId = BranchId.new(),
            employeeId = employeeId,
            username = "user@example.com",
            clientIp = null,
            permissions = EmployeePermission(),
        )

    @Before
    fun setUp() {
        TestPostgres.truncate()
        runBlocking {
            TestPostgres.db
                .sql("INSERT INTO organizations (id, name) VALUES (:id, :name)")
                .bind("id", orgId)
                .bind("name", "Org 1")
                .execute()
            listOf(emp1 to "Сотрудник 1", emp2 to "Сотрудник 2", stranger to "Посторонний").forEach { (id, name) ->
                TestPostgres.db
                    .sql("INSERT INTO employees (id, org_id, name, is_owner) VALUES (:id, :orgId, :name, false)")
                    .bind("id", id)
                    .bind("orgId", orgId)
                    .bind("name", name)
                    .execute()
            }
        }
    }

    private suspend fun countNotifications(): Long =
        run {
            TestPostgres.db
                .sql("SELECT COUNT(*) FROM notifications")
                .firstOrNull { row -> row.asLong(0) } ?: 0
        }

    private suspend fun countRecipients(): Long =
        run {
            TestPostgres.db
                .sql("SELECT COUNT(*) FROM notification_recipients")
                .firstOrNull { row -> row.asLong(0) } ?: 0
        }

    @Test
    fun `save создаёт уведомление и записи получателей`() =
        runTest {
            run {
                TestPostgres.db.transaction {
                    context(ctx(emp1)) {
                        notifications.new(content, listOf(emp1, emp2)).save()
                    }
                }
            }

            assertEquals(1, countNotifications())
            assertEquals(2, countRecipients())
        }

    @Test
    fun `of возвращает уведомление получателю и скрывает от постороннего`() =
        runTest {
            run {
                TestPostgres.db.transaction {
                    context(ctx(emp1)) {
                        notifications.new(content, listOf(emp1)).save()
                    }
                }
            }

            val (mine, myUnread) =
                run {
                    TestPostgres.db.transaction {
                        context(ctx(emp1)) {
                            notifications.of(null) to notifications.unreadCount()
                        }
                    }
                }

            assertEquals(1, mine.size)
            assertEquals("Изменено расписание группы «Йога»", mine.first().title(Lang.RU))
            assertEquals("Schedule changed for group “Йога”", mine.first().title(Lang.EN))
            assertEquals(NotificationSubject.Group(groupId), mine.first().subject)
            assertEquals(false, mine.first().isRead)
            assertEquals(1, myUnread)

            val (foreign, foreignUnread) =
                run {
                    TestPostgres.db.transaction {
                        context(ctx(stranger)) {
                            notifications.of(null) to notifications.unreadCount()
                        }
                    }
                }

            assertEquals(emptyList(), foreign)
            assertEquals(0, foreignUnread)
        }

    @Test
    fun `markAsRead помечает уведомление получателя и игнорирует чужой контекст`() =
        runTest {
            val id =
                run {
                    TestPostgres.db.transaction {
                        context(ctx(emp1)) {
                            val notification = notifications.new(content, listOf(emp1))
                            notification.save()
                            notification.id
                        }
                    }
                }

            run {
                TestPostgres.db.transaction {
                    context(ctx(stranger)) {
                        notifications.markAsRead(listOf(id))
                    }
                }
            }

            val stillUnread =
                run {
                    TestPostgres.db.transaction {
                        context(ctx(emp1)) { notifications.unreadCount() }
                    }
                }
            assertEquals(1, stillUnread)

            run {
                TestPostgres.db.transaction {
                    context(ctx(emp1)) { notifications.markAsRead(listOf(id)) }
                }
            }

            val (unread, read) =
                run {
                    TestPostgres.db.transaction {
                        context(ctx(emp1)) {
                            notifications.of(false) to notifications.of(true)
                        }
                    }
                }
            assertEquals(emptyList(), unread)
            assertEquals(1, read.size)
        }

    @Test
    fun `markAllAsRead помечает все уведомления сотрудника`() =
        runTest {
            run {
                TestPostgres.db.transaction {
                    context(ctx(emp1)) {
                        notifications.new(content, listOf(emp1)).save()
                        notifications.new(content.copy(groupName = "Пилатес"), listOf(emp1)).save()
                    }
                }
            }

            run {
                TestPostgres.db.transaction {
                    context(ctx(emp1)) { notifications.markAllAsRead() }
                }
            }

            val unread =
                run {
                    TestPostgres.db.transaction {
                        context(ctx(emp1)) { notifications.unreadCount() }
                    }
                }
            assertEquals(0, unread)
        }

    @Test
    fun `save с пустым списком получателей ничего не сохраняет`() =
        runTest {
            run {
                TestPostgres.db.transaction {
                    context(ctx(emp1)) {
                        notifications.new(content, emptyList()).save()
                    }
                }
            }

            assertEquals(0, countNotifications())
            assertEquals(0, countRecipients())
        }
}
