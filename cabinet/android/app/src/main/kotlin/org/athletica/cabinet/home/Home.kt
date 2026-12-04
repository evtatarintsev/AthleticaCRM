package org.athletica.cabinet.home

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material3.Badge
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.datetime.LocalDate
import org.athletica.cabinet.R
import org.athletica.cabinet.api.generated.CabinetApi
import org.athletica.cabinet.api.generated.ClientAppProfileSchema
import org.athletica.cabinet.api.generated.ClientAppProfilesResponse
import org.athletica.cabinet.cabinet.Avatar
import org.athletica.cabinet.payments.BalanceState
import org.athletica.cabinet.payments.BalanceTile
import org.athletica.cabinet.payments.MembershipBlock
import org.athletica.cabinet.schedule.NextSessionBlock
import org.athletica.cabinet.ui.CabinetCard
import org.athletica.cabinet.ui.Loaded
import org.athletica.cabinet.ui.Muted
import org.athletica.cabinet.ui.Title
import org.athletica.cabinet.visits.VisitsBlock

/** Инициалы имени [name]: «Иван Петров» → «ИП». */
fun initials(name: String): String =
    name
        .split(Regex("\\s+"))
        .filter { it.isNotEmpty() }
        .take(2)
        .joinToString("") { it.take(1).uppercase() }

/** Карточка баланса видна: баланс загружается, не загрузился или в нём есть что показать. */
private fun balanceShown(balance: BalanceState): Boolean = (balance.first as? Loaded.Ready)?.value?.let { it.balance.minorUnits != 0L || it.unpaidSessions != 0 || it.entries.isNotEmpty() } ?: true

/**
 * Главная профиля [profile]: шапка с профилем и бейджем приглашений, ближайшее занятие, абонемент,
 * баланс из уже загруженного [balance], посещения месяца и справка. [onPayments] — «Абонемент и оплата»,
 * [onSchedule] — расписание на неделе даты, [onVisits] — календарь посещений, [onSwitcher] — выбор профиля.
 */
@Composable
fun HomeScreen(
    api: CabinetApi,
    profiles: ClientAppProfilesResponse,
    profile: ClientAppProfileSchema,
    balance: BalanceState,
    onPayments: () -> Unit,
    onSchedule: (LocalDate?) -> Unit,
    onVisits: () -> Unit,
    onSwitcher: () -> Unit,
) {
    val switchLabel = stringResource(R.string.profiles_switch)
    CabinetCard(Modifier.semantics { contentDescription = switchLabel }, onClick = onSwitcher) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Avatar(initials(profile.clientName))
            Column(Modifier.weight(1f)) {
                Text(profile.clientName, fontWeight = FontWeight.Bold)
                Muted(profile.orgName)
            }
            if (profiles.newInvitations > 0) {
                Badge { Text(profiles.newInvitations.toString()) }
            }
            Icon(Icons.Filled.KeyboardArrowDown, null)
        }
    }
    Title(stringResource(R.string.home_greeting))
    Muted(stringResource(R.string.home_cabinetOf, profile.clientName))
    NextSessionBlock(api, profile, onSchedule)
    MembershipBlock(api, profile, onPayments)
    Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        if (balanceShown(balance)) {
            Column(Modifier.weight(1f).fillMaxHeight()) { BalanceTile(balance, onPayments, Modifier.fillMaxHeight()) }
        }
        Column(Modifier.weight(1f).fillMaxHeight()) { VisitsBlock(api, profile, onVisits, Modifier.fillMaxHeight()) }
        if (!balanceShown(balance)) {
            Spacer(Modifier.weight(1f))
        }
    }
    MedicalCertificateBlock(api, profile)
}
