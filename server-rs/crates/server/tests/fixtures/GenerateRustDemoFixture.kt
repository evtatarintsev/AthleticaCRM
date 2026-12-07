package org.athletica.crm

import kotlinx.coroutines.test.runTest
import kotlinx.datetime.LocalDate
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject
import org.athletica.crm.demo.DemoFixture
import kotlin.random.Random
import kotlin.test.Test
import kotlin.time.Duration.Companion.minutes
import java.io.File

/**
 * Генератор `kotlin_demo.json` — эталон демо-наполнения Kotlin (`DemoData`, профиль `small`, зерно 1, дата
 * [TODAY], пояс `Asia/Yekaterinburg`): пары «SQL-проба → значение» по наполненной организации и
 * последовательность `Random(42)`. Rust-тест выполняет те же пробы над своим наполнением с тем же зерном.
 * Не входит в сборку: для перегенерации скопировать в `server/src/test/kotlin/org/athletica/crm/`, выполнить
 * `./gradlew test --tests "org.athletica.crm.GenerateRustDemoFixture"` в `server/` и удалить копию.
 */
class GenerateRustDemoFixture {
    @Test
    fun generate() =
        runTest(timeout = 10.minutes) {
            TestPostgres.truncate()
            val orgId = DemoFixture.signup()
            val summary = DemoFixture.fill(orgId, seed = 1, today = TODAY)
            val random = Random(42)
            val values = PROBES.map { (_, sql) -> TestPostgres.db.sql(sql).bind("org", orgId).firstOrNull { it.get("v", String::class.java) } }
            val json =
                buildJsonObject {
                    put("today", TODAY.toString())
                    put("timezone", DemoFixture.TIMEZONE)
                    put("seed", 1)
                    putJsonObject("summary") {
                        put("clients", summary.clients)
                        put("groups", summary.groups)
                        put("sessions", summary.sessions)
                        put("sales", summary.sales)
                    }
                    putJsonArray("probes") {
                        PROBES.zip(values).forEach { (probe, value) ->
                            val (name, sql) = probe
                            add(
                                buildJsonObject {
                                    put("name", name)
                                    put("sql", sql)
                                    put("value", value)
                                },
                            )
                        }
                    }
                    putJsonArray("random42") {
                        repeat(5) { add(JsonPrimitive(random.nextInt().toLong())) }
                        repeat(5) { add(JsonPrimitive(random.nextInt(7).toLong())) }
                        repeat(5) { add(JsonPrimitive(random.nextInt(10, 1000).toLong())) }
                        repeat(5) { add(JsonPrimitive(random.nextDouble().toRawBits())) }
                        repeat(5) { add(JsonPrimitive(if (random.nextBoolean()) 1L else 0L)) }
                        (1..10).toList().shuffled(random).forEach { add(JsonPrimitive(it.toLong())) }
                        add(JsonPrimitive(random.nextInt(16).toLong()))
                        add(JsonPrimitive(random.nextInt(1).toLong()))
                        add(JsonPrimitive(random.nextInt().toLong()))
                    }
                }
            File("../server-rs/crates/server/tests/fixtures/kotlin_demo.json")
                .writeText(Json { prettyPrint = true }.encodeToString(json) + "\n")
        }

    private companion object {
        /** «Сегодня» эталона: в прошлом, чтобы занятия истории можно было провести по часам. */
        val TODAY = LocalDate(2026, 11, 25)

        /** Пояс организации в выражениях проб. */
        const val TZ = "'Asia/Yekaterinburg'"

        /** Пробы: имя и SQL с параметром `:org`, возвращающий текст в колонке `v`. */
        val PROBES =
            listOf(
                "branches" to "SELECT string_agg(name, '|' ORDER BY name COLLATE \"C\") AS v FROM branches WHERE org_id = :org",
                "halls" to "SELECT string_agg(b.name || '/' || h.name, '|' ORDER BY b.name COLLATE \"C\", h.name COLLATE \"C\") AS v FROM halls h JOIN branches b ON b.id = h.branch_id WHERE h.org_id = :org",
                "roles" to
                    "SELECT string_agg(r.name || ':' || coalesce((SELECT string_agg(permission_key, ',' ORDER BY permission_key COLLATE \"C\") FROM role_permissions rp WHERE rp.role_id = r.id), ''), '|' ORDER BY r.name COLLATE \"C\") AS v " +
                    "FROM roles r WHERE r.org_id = :org",
                "employees" to
                    "SELECT string_agg(e.name || ';' || coalesce(e.phone_no, '') || ';' || coalesce(e.email, '') || ';' || e.all_branches_access || ';' || e.is_owner || ';' || " +
                    "coalesce((SELECT string_agg(r.name, ',' ORDER BY r.name COLLATE \"C\") FROM employee_roles er JOIN roles r ON r.id = er.role_id WHERE er.employee_id = e.id), '') || ';' || " +
                    "coalesce((SELECT string_agg(b.name, ',' ORDER BY b.name COLLATE \"C\") FROM employee_branches eb JOIN branches b ON b.id = eb.branch_id WHERE eb.employee_id = e.id), ''), " +
                    "'|' ORDER BY e.name COLLATE \"C\", e.phone_no COLLATE \"C\") AS v FROM employees e WHERE e.org_id = :org",
                "disciplines" to "SELECT string_agg(name, '|' ORDER BY name COLLATE \"C\") AS v FROM disciplines WHERE org_id = :org",
                "leadSources" to "SELECT string_agg(name || ':' || description, '|' ORDER BY name COLLATE \"C\") AS v FROM lead_sources WHERE org_id = :org",
                "customFields" to
                    "SELECT string_agg(entity_type || ':' || field_key || ':' || label || ':' || field_type || ':' || config::text || ':' || is_required || is_searchable || is_sortable || ':' || display_order, " +
                    "'|' ORDER BY display_order) AS v FROM custom_field_definitions WHERE org_id = :org",
                "tariffs" to
                    "SELECT string_agg(name || ':' || coalesce(sessions_count::text, '-') || ':' || duration_value || duration_unit || ':' || price || ':' || is_archived, '|' ORDER BY name COLLATE \"C\") AS v " +
                    "FROM subscription_tariffs WHERE org_id = :org",
                "attendanceLabels" to
                    "SELECT string_agg(name || ':' || scope || ':' || position || ':' || (archived_at IS NULL), '|' ORDER BY position) AS v FROM attendance_labels WHERE org_id = :org",
                "cashAccounts" to "SELECT string_agg(name || ':' || kind || ':' || archived || ':' || (branch_id IS NULL), '|' ORDER BY name COLLATE \"C\") AS v FROM cash_accounts WHERE org_id = :org",
                "groups" to
                    "SELECT string_agg(g.name || ':' || b.name || ':' || g.shown_in_widgets || ':' || ':' || (g.created_at AT TIME ZONE $TZ)::date || ':' || " +
                    "(SELECT string_agg(d.name, ',' ORDER BY d.name COLLATE \"C\") FROM group_disciplines gd JOIN disciplines d ON d.id = gd.discipline_id WHERE gd.group_id = g.id) || ':' || " +
                    "(SELECT string_agg(e.name, ',' ORDER BY e.name COLLATE \"C\") FROM group_employees ge JOIN employees e ON e.id = ge.employee_id WHERE ge.group_id = g.id), '|' ORDER BY g.name COLLATE \"C\") AS v " +
                    "FROM groups g JOIN branches b ON b.id = g.branch_id WHERE g.org_id = :org",
                "slots" to
                    "SELECT string_agg(g.name || ':' || ss.day_of_week || ':' || ss.start_time || '-' || ss.end_time || ':' || h.name || ':' || ss.validity::text, '|' ORDER BY g.name COLLATE \"C\", ss.day_of_week, ss.start_time) AS v " +
                    "FROM schedule_slots ss JOIN groups g ON g.id = ss.group_id JOIN halls h ON h.id = ss.hall_id WHERE ss.org_id = :org",
                "clients" to "SELECT count(*)::text AS v FROM clients WHERE org_id = :org",
                "clientRows" to
                    "SELECT md5(string_agg(c.name || ';' || coalesce(c.birthday::text, '') || ';' || c.gender || ';' || c.state || ';' || coalesce(ls.name, '') || ';' || c.custom_fields::text || ';' || " +
                    "(c.created_at AT TIME ZONE $TZ)::date, '|' ORDER BY c.name COLLATE \"C\", c.birthday, c.custom_fields::text COLLATE \"C\")) AS v " +
                    "FROM clients c LEFT JOIN lead_sources ls ON ls.id = c.lead_source_id WHERE c.org_id = :org",
                "contacts" to
                    "SELECT count(*) || ':' || md5(string_agg(c.name || ';' || cc.type || ';' || cc.value || ';' || coalesce(cc.label, '') || ';' || cc.is_primary || ';' || cc.position, '|' ORDER BY c.name COLLATE \"C\", cc.value COLLATE \"C\")) AS v " +
                    "FROM client_contacts cc JOIN clients c ON c.id = cc.client_id WHERE cc.org_id = :org",
                "notes" to
                    "SELECT count(*) || ':' || md5(string_agg(c.name || ';' || n.text || ';' || (n.created_at AT TIME ZONE $TZ)::date, '|' ORDER BY c.name COLLATE \"C\", n.text COLLATE \"C\")) AS v " +
                    "FROM client_notes n JOIN clients c ON c.id = n.client_id WHERE n.org_id = :org",
                "enrollments" to
                    "SELECT count(*) || ':' || count(e.left_at) || ':' || md5(string_agg(g.name || ';' || c.name || ';' || (e.enrolled_at AT TIME ZONE $TZ)::date || ';' || coalesce(((e.left_at AT TIME ZONE $TZ)::date)::text, ''), " +
                    "'|' ORDER BY g.name COLLATE \"C\", c.name COLLATE \"C\", e.enrolled_at)) AS v FROM enrollments e JOIN groups g ON g.id = e.group_id JOIN clients c ON c.id = e.client_id WHERE g.org_id = :org",
                "sessionsByStatus" to
                    "SELECT string_agg(status || '=' || n, ',' ORDER BY status COLLATE \"C\") AS v FROM (SELECT status::text AS status, count(*) AS n FROM sessions WHERE org_id = :org GROUP BY 1) t",
                "sessionRows" to
                    "SELECT md5(string_agg(g.name || ';' || s.date || ';' || s.start_time || '-' || s.end_time || ';' || h.name || ';' || s.status || ';' || coalesce(s.origin_date::text, '') || ';' || " +
                    "(SELECT coalesce(string_agg(e.name, ',' ORDER BY e.name COLLATE \"C\"), '') FROM session_employees se JOIN employees e ON e.id = se.employee_id WHERE se.session_id = s.id), '|' ORDER BY g.name COLLATE \"C\", s.date, s.start_time)) AS v " +
                    "FROM sessions s JOIN groups g ON g.id = s.group_id JOIN halls h ON h.id = s.hall_id WHERE s.org_id = :org",
                "attendanceByKind" to
                    "SELECT string_agg(k || '=' || n, ',' ORDER BY k COLLATE \"C\") AS v FROM (SELECT sa.kind || '/' || coalesce(sa.presence::text, '-') AS k, count(*) AS n " +
                    "FROM session_attendance sa JOIN sessions s ON s.id = sa.session_id WHERE s.org_id = :org GROUP BY 1) t",
                "attendanceRows" to
                    "SELECT md5(string_agg(g.name || ';' || s.date || ';' || c.name || ';' || sa.kind || ';' || coalesce(sa.presence::text, '-') || ';' || " +
                    "(SELECT coalesce(string_agg(l.name, ',' ORDER BY l.name COLLATE \"C\"), '') FROM session_attendance_labels sal JOIN attendance_labels l ON l.id = sal.label_id WHERE sal.attendance_id = sa.id), " +
                    "'|' ORDER BY g.name COLLATE \"C\", s.date, c.name COLLATE \"C\")) AS v FROM session_attendance sa JOIN sessions s ON s.id = sa.session_id JOIN groups g ON g.id = s.group_id JOIN clients c ON c.id = sa.client_id WHERE s.org_id = :org",
                "sales" to
                    "SELECT count(DISTINCT s.id) || ':' || sum(i.amount) || ':' || md5(string_agg(c.name || ';' || s.sold_on || ';' || i.kind || ';' || i.name || ';' || i.quantity || ';' || i.unit_price, '|' ORDER BY c.name COLLATE \"C\", s.sold_on, i.name COLLATE \"C\")) AS v " +
                    "FROM sales s JOIN sale_items i ON i.sale_id = s.id JOIN clients c ON c.id = s.client_id WHERE s.org_id = :org",
                "memberships" to
                    "SELECT count(*) || ':' || md5(string_agg(c.name || ';' || m.name || ';' || m.state || ';' || m.activation_mode || ';' || coalesce(m.activate_on::text, '') || ';' || coalesce(m.activation_deadline::text, '') || ';' || " +
                    "m.start_date || ';' || m.end_date || ';' || coalesce(m.sessions_total::text, '-') || ';' || coalesce(m.sessions_remaining::text, '-') || ';' || m.duration_value || m.duration_unit || ';' || m.close_mode || ';' || " +
                    "m.issued_on || ';' || coalesce(m.freeze_start::text, '') || ';' || coalesce(m.freeze_end::text, '') || ';' || coalesce(m.freeze_reason, '') || ';' || coalesce(m.closed_on::text, ''), '|' ORDER BY c.name COLLATE \"C\", m.issued_on, m.name COLLATE \"C\")) AS v " +
                    "FROM memberships m JOIN clients c ON c.id = m.client_id WHERE m.org_id = :org",
                "membershipEvents" to "SELECT string_agg(kind || '=' || n, ',' ORDER BY kind COLLATE \"C\") AS v FROM (SELECT kind, count(*) AS n FROM membership_events WHERE org_id = :org GROUP BY 1) t",
                "ledgerTransactions" to
                    "SELECT string_agg(kind || '=' || n || '/' || d, ',' ORDER BY kind COLLATE \"C\") AS v FROM (SELECT kind, count(*) AS n, md5(string_agg(occurred_on::text || advance_used, ',' ORDER BY occurred_on, advance_used)) AS d " +
                    "FROM ledger_transactions WHERE org_id = :org GROUP BY 1) t",
                "ledgerBalances" to
                    "SELECT string_agg(kind || '=' || total, ',' ORDER BY kind COLLATE \"C\") AS v FROM (SELECT a.kind, sum(p.amount) AS total FROM ledger_postings p JOIN ledger_accounts a ON a.id = p.account_id " +
                    "WHERE a.org_id = :org GROUP BY 1) t",
                "tasks" to
                    "SELECT count(*) || ':' || md5(string_agg(t.title || ';' || t.description || ';' || coalesce(c.name, '') || ';' || coalesce(e.name, '') || ';' || t.status || ';' || coalesce((t.due_date AT TIME ZONE 'UTC')::text, '') || ';' || " +
                    "(t.created_at AT TIME ZONE $TZ)::date || ';' || coalesce(((t.completed_at AT TIME ZONE $TZ)::date)::text, ''), '|' ORDER BY t.due_date, c.name COLLATE \"C\", t.title COLLATE \"C\", e.name COLLATE \"C\")) AS v " +
                    "FROM tasks t LEFT JOIN clients c ON c.id = t.client_id LEFT JOIN employees e ON e.id = t.assignee_id WHERE t.org_id = :org",
                "notifications" to "SELECT count(*)::text AS v FROM notifications WHERE org_id = :org",
                "domainEvents" to "SELECT string_agg(event_type || '=' || n, ',' ORDER BY event_type COLLATE \"C\") AS v FROM (SELECT event_type, count(*) AS n FROM domain_events WHERE org_id = :org GROUP BY 1) t",
                "audit" to
                    "SELECT string_agg(k || '=' || n, ',' ORDER BY k COLLATE \"C\") AS v FROM (SELECT coalesce(entity_type, '-') || '/' || action_type AS k, count(*) AS n FROM audit_logs WHERE org_id = :org GROUP BY 1) t",
                "clientNames" to "SELECT string_agg(name, '|' ORDER BY name COLLATE \"C\") AS v FROM clients WHERE org_id = :org",
                "contactRows" to
                    "SELECT string_agg(c.name || ';' || cc.type || ';' || cc.value || ';' || coalesce(cc.label, '') || ';' || cc.is_primary || ';' || cc.position, '|' ORDER BY c.name COLLATE \"C\", cc.value COLLATE \"C\") AS v " +
                    "FROM client_contacts cc JOIN clients c ON c.id = cc.client_id WHERE cc.org_id = :org",
                "auditDays" to
                    "SELECT count(DISTINCT (created_at AT TIME ZONE $TZ)::date)::text AS v FROM audit_logs WHERE org_id = :org",
            )
    }
}
