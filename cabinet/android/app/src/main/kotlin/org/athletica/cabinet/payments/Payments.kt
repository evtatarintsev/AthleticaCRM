package org.athletica.cabinet.payments

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import org.athletica.cabinet.R
import org.athletica.cabinet.api.generated.CabinetApi
import org.athletica.cabinet.api.generated.ClientAppBalanceEntrySchema
import org.athletica.cabinet.api.generated.ClientAppBalanceResponse
import org.athletica.cabinet.api.generated.ClientAppMembershipSchema
import org.athletica.cabinet.api.generated.ClientAppMembershipState
import org.athletica.cabinet.api.generated.ClientAppProfileSchema
import org.athletica.cabinet.api.generated.LedgerKind
import org.athletica.cabinet.ui.CabinetCard
import org.athletica.cabinet.ui.Loaded
import org.athletica.cabinet.ui.LoadedContent
import org.athletica.cabinet.ui.Muted
import org.athletica.cabinet.ui.Palette
import org.athletica.cabinet.ui.Tag
import org.athletica.cabinet.ui.Title
import org.athletica.cabinet.ui.dayMonth
import org.athletica.cabinet.ui.formatMoney
import org.athletica.cabinet.ui.fullDate
import org.athletica.cabinet.ui.rememberLoaded

/** Состояние баланса и его перезагрузка, общие для главной, раздела оплаты и точки долга в меню. */
typealias BalanceState = Pair<Loaded<ClientAppBalanceResponse>, () -> Unit>

/** Баланс отрицательный — у клиента долг. */
private val ClientAppBalanceResponse.inDebt get() = balance.minorUnits < 0

/**
 * Раздел «Абонемент и оплата» профиля [profile]: баланс или долг из уже загруженного [balance],
 * абонементы и история движений баланса. Кнопок оплаты и продления нет.
 */
@Composable
fun PaymentsScreen(
    api: CabinetApi,
    profile: ClientAppProfileSchema,
    balance: BalanceState,
) {
    Title(stringResource(R.string.payments_title))
    LoadedContent(balance.first, balance.second) { BalanceCard(it) }
    MembershipCards(api, profile)
    (balance.first as? Loaded.Ready)?.let { BalanceHistory(it.value) }
}

/**
 * Карточка баланса на главной по уже загруженному [balance]: сумма, долг красным, «Подробнее».
 * Без данных скрыта. [onOpen] — открыть «Абонемент и оплата».
 */
@Composable
fun BalanceTile(
    balance: BalanceState,
    onOpen: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val locale = LocalConfiguration.current.locales[0]
    LoadedContent(balance.first, balance.second) {
        if (it.balance.minorUnits == 0L && it.unpaidSessions == 0 && it.entries.isEmpty()) {
            return@LoadedContent
        }
        CabinetCard(modifier, onClick = onOpen) {
            Muted(stringResource(R.string.balance_title))
            Text(
                formatMoney(it.balance, locale),
                style = MaterialTheme.typography.titleLarge,
                color = if (it.inDebt) Palette.danger else Palette.text,
            )
            Text(stringResource(R.string.balance_details), color = Palette.accent)
        }
    }
}

/** Карточка баланса в «Абонемент и оплата»: сумма или долг, неоплаченные занятия с подсказкой. */
@Composable
private fun BalanceCard(balance: ClientAppBalanceResponse) {
    val locale = LocalConfiguration.current.locales[0]
    CabinetCard {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Muted(stringResource(R.string.balance_title))
            if (balance.inDebt) {
                Tag(stringResource(R.string.balance_debt), Palette.dangerSoft, Palette.danger)
            }
        }
        Text(
            formatMoney(balance.balance, locale),
            style = MaterialTheme.typography.headlineMedium,
            color = if (balance.inDebt) Palette.danger else Palette.text,
        )
        if (balance.unpaidSessions > 0) {
            Muted("${stringResource(R.string.balance_unpaid, balance.unpaidSessions)}. ${stringResource(R.string.balance_unpaidHint)}")
        }
    }
}

/** История движений баланса [balance] с типом операции и датой. */
@Composable
private fun BalanceHistory(balance: ClientAppBalanceResponse) {
    val locale = LocalConfiguration.current.locales[0]
    Text(stringResource(R.string.balance_history), style = MaterialTheme.typography.titleMedium)
    if (balance.entries.isEmpty()) {
        CabinetCard { Muted(stringResource(R.string.balance_empty)) }
        return
    }
    CabinetCard {
        balance.entries.forEach {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                Column {
                    Text(stringResource(entryLabel(it)))
                    Muted(fullDate(it.occurredOn, locale))
                }
                Text(
                    formatMoney(it.amount, locale, signed = true),
                    fontWeight = FontWeight.Bold,
                    color = if (it.amount.minorUnits > 0) Palette.accent else Palette.text,
                )
            }
        }
    }
}

/** Тип операции [entry] понятными словами; корректировка — по знаку суммы. */
private fun entryLabel(entry: ClientAppBalanceEntrySchema): Int =
    when (entry.kind) {
        LedgerKind.SALE -> R.string.balance_kind_sale
        LedgerKind.SALE_RETURN -> R.string.balance_kind_saleReturn
        LedgerKind.PAYMENT -> R.string.balance_kind_payment
        LedgerKind.PAYOUT -> R.string.balance_kind_payout
        LedgerKind.ADJUSTMENT -> if (entry.amount.minorUnits < 0) R.string.balance_kind_debit else R.string.balance_kind_credit
        LedgerKind.INCOME -> R.string.balance_kind_income
        LedgerKind.EXPENSE -> R.string.balance_kind_expense
        LedgerKind.TRANSFER -> R.string.balance_kind_transfer
        LedgerKind.OPENING -> R.string.balance_kind_opening
        LedgerKind.REVERSAL -> R.string.balance_kind_reversal
    }

/** Абонемент действует или ждёт активации — показывается среди текущих, а не в истории. */
private val ClientAppMembershipSchema.isCurrent
    get() = (state == ClientAppMembershipState.ACTIVE && !ended) || state == ClientAppMembershipState.INACTIVE

/** Абонементы профиля [profile]. */
@Composable
private fun memberships(
    api: CabinetApi,
    profile: ClientAppProfileSchema,
) = rememberLoaded("memberships/${profile.orgId.value}/${profile.clientId.value}") { api.memberships(profile.orgId, profile.clientId) }

/** Название абонемента [membership], жёлтая «Заканчивается», полоса остатка и строки состояния. */
@Composable
private fun MembershipSummary(membership: ClientAppMembershipSchema) {
    val locale = LocalConfiguration.current.locales[0]
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        Text(membership.name, fontWeight = FontWeight.Bold)
        if (membership.endingSoon.isNotEmpty()) {
            Tag(stringResource(R.string.memberships_endingSoon), Palette.warningSoft, Palette.warningText)
        }
    }
    val total = membership.sessionsTotal
    val remaining = membership.sessionsRemaining
    if (total != null && remaining != null && total > 0) {
        LinearProgressIndicator({ remaining.toFloat() / total }, Modifier.fillMaxWidth())
    }
    val sessions =
        if (total == null || remaining == null) {
            stringResource(R.string.memberships_unlimited)
        } else {
            stringResource(R.string.memberships_left, remaining, total)
        }
    val end = membership.endDate
    val active = membership.state == ClientAppMembershipState.ACTIVE
    Muted(if (active && !membership.ended && end != null) "$sessions, ${stringResource(R.string.memberships_until, dayMonth(end, locale))}" else sessions)
    membership.freeze?.let { Muted(stringResource(R.string.memberships_frozen, dayMonth(it.startDate, locale), dayMonth(it.endDate, locale))) }
    when (membership.state) {
        ClientAppMembershipState.INACTIVE ->
            Muted(
                membership.activateOn?.let { stringResource(R.string.memberships_startsOn, dayMonth(it, locale)) }
                    ?: stringResource(R.string.memberships_startsOnVisit),
            )
        ClientAppMembershipState.ACTIVE -> if (membership.ended) Muted(stringResource(R.string.memberships_ended))
        ClientAppMembershipState.CLOSED -> membership.closedOn?.let { Muted(stringResource(R.string.memberships_closedOn, dayMonth(it, locale))) }
        ClientAppMembershipState.REVOKED -> Muted(stringResource(R.string.memberships_revoked))
    }
}

/**
 * Карточка текущего абонемента профиля [profile] на главной: действующий, иначе неактивированный;
 * без них — «действующих нет»; без абонементов вовсе карточка скрыта. [onOpen] — «Абонемент и оплата».
 */
@Composable
fun MembershipBlock(
    api: CabinetApi,
    profile: ClientAppProfileSchema,
    onOpen: () -> Unit,
) {
    val (state, reload) = memberships(api, profile)
    LoadedContent(state, reload) { response ->
        val all = response.memberships
        if (all.isEmpty()) {
            return@LoadedContent
        }
        val current =
            all.firstOrNull { it.state == ClientAppMembershipState.ACTIVE && !it.ended }
                ?: all.firstOrNull { it.state == ClientAppMembershipState.INACTIVE }
        CabinetCard(onClick = onOpen) {
            if (current == null) {
                Muted(stringResource(R.string.memberships_none))
            } else {
                MembershipSummary(current)
            }
        }
    }
}

/** Карточка абонемента [membership] с раскрываемыми списаниями. */
@Composable
private fun Membership(membership: ClientAppMembershipSchema) {
    val locale = LocalConfiguration.current.locales[0]
    var open by remember { mutableStateOf(false) }
    CabinetCard {
        MembershipSummary(membership)
        TextButton({ open = !open }) { Text(stringResource(R.string.memberships_debits, membership.debits.size)) }
        if (open && membership.debits.isEmpty()) {
            Muted(stringResource(R.string.memberships_noDebits))
        }
        if (open) {
            membership.debits.forEach {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(dayMonth(it.sessionDate, locale))
                    it.groupName?.let { name -> Muted(name) }
                }
            }
        }
    }
}

/** Абонементы профиля [profile] в «Абонемент и оплата»: текущие карточками, затем прошлые. */
@Composable
private fun MembershipCards(
    api: CabinetApi,
    profile: ClientAppProfileSchema,
) {
    val (state, reload) = memberships(api, profile)
    LoadedContent(state, reload) { response ->
        val all = response.memberships
        if (all.isEmpty()) {
            return@LoadedContent
        }
        val (current, past) = all.partition { it.isCurrent }
        if (current.isEmpty()) {
            CabinetCard { Muted(stringResource(R.string.memberships_none)) }
        }
        current.forEach { Membership(it) }
        if (past.isNotEmpty()) {
            Text(stringResource(R.string.memberships_past), style = MaterialTheme.typography.titleMedium)
            past.forEach { Membership(it) }
        }
    }
}
