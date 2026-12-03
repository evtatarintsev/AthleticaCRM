package org.athletica.crm.read.groups

import kotlinx.datetime.LocalDate
import org.athletica.crm.api.generated.models.GroupDetailResponse
import org.athletica.crm.api.generated.models.GroupListResponse
import org.athletica.crm.api.generated.models.GroupRosterResponse
import org.athletica.crm.api.generated.models.GroupSelectItem
import org.athletica.crm.api.generated.models.GroupSessionsResponse
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.DisciplineId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.GroupId
import org.athletica.crm.storage.Transaction
import kotlin.time.Instant

/**
 * Параметры выборки списка групп. Пустой список означает отсутствие фильтра,
 * пустая строка поиска приводится к `null` вызывающим слоем.
 */
data class GroupListQuery(
    /** Поиск по подстроке в названии (регистронезависимо). `null` или пробельная строка — без поиска. */
    val nameQuery: String? = null,
    /** Оставить группы, у которых есть хотя бы одна из дисциплин. */
    val disciplineIds: List<DisciplineId> = emptyList(),
    /** Оставить группы, у которых есть хотя бы один из тренеров. */
    val employeeIds: List<EmployeeId> = emptyList(),
    /** «Сегодня» организации: по нему выбирается действующая версия расписания. */
    val today: LocalDate,
)

/**
 * Read-проекция списка групп: расписание с названиями залов и тренеры приходят
 * JSONB-агрегатами, без загрузки справочников сотрудников и залов целиком.
 */
interface GroupListView {
    /**
     * Возвращает группы, подходящие под [query].
     * `total` в ответе — общее число групп организации (и филиала, если он задан)
     * без учёта фильтров: список групп не постраничный.
     */
    context(ctx: EmployeeRequestContext, tr: Transaction)
    suspend fun list(query: GroupListQuery): GroupListResponse

    /** Возвращает группы в сокращённом виде для выпадающих списков. */
    context(ctx: EmployeeRequestContext, tr: Transaction)
    suspend fun forSelect(): List<GroupSelectItem>
}

/**
 * Read-проекция карточки группы: расписание с названиями залов, дисциплины,
 * тренеры и активные участники — одним запросом.
 */
interface GroupDetailView {
    /**
     * Возвращает карточку группы [id] с расписанием, действующим на дату [today];
     * ошибка, если группа не найдена в организации.
     */
    context(ctx: EmployeeRequestContext, tr: Transaction)
    suspend fun byId(id: GroupId, today: LocalDate): GroupDetailResponse
}

/** Параметры выборки занятий группы; период проверен маршрутом. */
data class GroupSessionsQuery(
    /** Группа. */
    val groupId: GroupId,
    /** Первый день периода включительно. */
    val from: LocalDate,
    /** Последний день периода включительно. */
    val to: LocalDate,
    /** Момент «сейчас»: по нему выбираются последнее прошедшее и ближайшее занятия. */
    val now: Instant,
)

/**
 * Read-проекция блока «Занятия» карточки группы: занятия группы за период во всех статусах
 * и закреплённые последнее и ближайшее занятия. Только читает уже материализованные занятия.
 */
interface GroupSessionsView {
    /**
     * Возвращает занятия группы и периода из [query]; ошибка `GROUP_NOT_FOUND`, если группы
     * нет в текущем филиале организации.
     */
    context(ctx: EmployeeRequestContext, tr: Transaction)
    suspend fun list(query: GroupSessionsQuery): GroupSessionsResponse
}

/** Параметры выборки состава группы. */
data class GroupRosterQuery(
    /** Группа. */
    val groupId: GroupId,
    /** Момент запроса: по нему в часовом поясе организации определяется «сегодня». */
    val now: Instant,
)

/**
 * Read-проекция состава группы для её карточки: активные участники с абонементом, действующим
 * в группе, неоплаченными занятиями, балансом и причиной внимания.
 */
interface GroupRosterView {
    /**
     * Возвращает состав группы из [query], упорядоченный по причине внимания и имени; ошибка
     * `GROUP_NOT_FOUND`, если группы нет в текущем филиале организации.
     */
    context(ctx: EmployeeRequestContext, tr: Transaction)
    suspend fun list(query: GroupRosterQuery): GroupRosterResponse
}
