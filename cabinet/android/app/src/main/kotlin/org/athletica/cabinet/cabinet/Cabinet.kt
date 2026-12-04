package org.athletica.cabinet.cabinet

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.DateRange
import androidx.compose.material.icons.filled.Email
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.Menu
import androidx.compose.material.icons.filled.ShoppingCart
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.navigation.NavController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import kotlinx.coroutines.launch
import kotlinx.datetime.LocalDate
import kotlinx.datetime.TimeZone
import kotlinx.datetime.toLocalDateTime
import org.athletica.cabinet.CabinetApplication
import org.athletica.cabinet.R
import org.athletica.cabinet.api.generated.ApiError
import org.athletica.cabinet.api.generated.ApiResult
import org.athletica.cabinet.api.generated.CabinetApi
import org.athletica.cabinet.api.generated.ClientAppBalanceResponse
import org.athletica.cabinet.api.generated.ClientAppInvitationRequest
import org.athletica.cabinet.api.generated.ClientAppProfileSchema
import org.athletica.cabinet.api.generated.ClientAppProfilesResponse
import org.athletica.cabinet.api.generated.OrgId
import org.athletica.cabinet.chat.ChatScreen
import org.athletica.cabinet.devices.DevicesScreen
import org.athletica.cabinet.home.HomeScreen
import org.athletica.cabinet.more.MoreScreen
import org.athletica.cabinet.payments.PaymentsScreen
import org.athletica.cabinet.policy.PolicyScreen
import org.athletica.cabinet.schedule.ScheduleScreen
import org.athletica.cabinet.session.ProfileKey
import org.athletica.cabinet.session.selectedProfile
import org.athletica.cabinet.ui.CabinetCard
import org.athletica.cabinet.ui.ErrorText
import org.athletica.cabinet.ui.Loaded
import org.athletica.cabinet.ui.LoadedContent
import org.athletica.cabinet.ui.Muted
import org.athletica.cabinet.ui.Palette
import org.athletica.cabinet.ui.ScreenHead
import org.athletica.cabinet.ui.Title
import org.athletica.cabinet.ui.dayMonth
import org.athletica.cabinet.ui.errorText
import org.athletica.cabinet.ui.rememberLoaded
import org.athletica.cabinet.visits.VisitsScreen
import org.athletica.cabinet.ui.Screen as ScreenColumn

/** Раздел нижнего меню. */
enum class Section { HOME, SCHEDULE, PAYMENTS, CHAT, MORE }

/** Маршрут раздела в навигации. */
private val Section.route get() = name.lowercase()

/** Вложенные экраны поверх раздела. */
private object Page {
    const val VISITS = "visits"
    const val DEVICES = "devices"
    const val POLICY = "policy"
    const val SWITCHER = "switcher"
}

/**
 * Кабинет вошедшего человека: профили аккаунта, неподключённые приглашения и разделы выбранного
 * профиля. Выбор профиля запоминается на устройстве и читается до первого показа разделов, иначе
 * мелькнул бы первый профиль.
 */
@Composable
fun Cabinet(app: CabinetApplication) {
    val api = app.client.api
    val (state, reload) = rememberLoaded("profiles") { api.profiles() }
    var connecting by remember { mutableStateOf(false) }
    var visit by remember { mutableIntStateOf(0) }
    val stored by produceState<Loaded<ProfileKey?>>(Loaded.Loading) { value = Loaded.Ready(app.profiles.stored()) }
    var chosen by remember { mutableStateOf<ProfileKey?>(null) }
    val scope = rememberCoroutineScope()
    val loaded = state as? Loaded.Ready
    val storedKey = stored as? Loaded.Ready
    if (loaded == null || storedKey == null) {
        ScreenColumn(Modifier.safeDrawingPadding()) { LoadedContent(state, reload) {} }
        return
    }
    val profiles = loaded.value
    val profile = selectedProfile(profiles.profiles, chosen ?: storedKey.value)
    if (connecting || (profile == null && profiles.newInvitations > 0)) {
        ScreenColumn(Modifier.safeDrawingPadding()) {
            Invitations(
                api,
                visit,
                onBack = if (profile == null) null else ({ connecting = false }),
                onChanged = {
                    connecting = false
                    visit++
                    reload()
                },
            )
        }
        return
    }
    if (profile == null) {
        ScreenColumn(Modifier.safeDrawingPadding()) { CabinetCard { Text(stringResource(R.string.profiles_empty)) } }
        return
    }
    key(profile.orgId, profile.clientId) {
        Sections(
            app,
            profiles,
            profile,
            onSelect = {
                val next = ProfileKey(it.orgId, it.clientId)
                chosen = next
                scope.launch { app.profiles.store(next) }
            },
            onInvitations = {
                visit++
                connecting = true
            },
        )
    }
}

/**
 * Разделы профиля [profile] с нижним меню. Баланс загружается здесь один раз на профиль: им пользуются
 * главная, «Абонемент и оплата» и красная точка долга на значке кошелька.
 */
@Composable
private fun Sections(
    app: CabinetApplication,
    profiles: ClientAppProfilesResponse,
    profile: ClientAppProfileSchema,
    onSelect: (ClientAppProfileSchema) -> Unit,
    onInvitations: () -> Unit,
) {
    val api = app.client.api
    val nav = rememberNavController()
    var section by remember { mutableStateOf(Section.HOME) }
    DisposableEffect(nav) {
        val listener =
            NavController.OnDestinationChangedListener { _, destination, _ ->
                Section.entries.firstOrNull { destination.route?.substringBefore('?') == it.route }?.let { section = it }
            }
        nav.addOnDestinationChangedListener(listener)
        onDispose { nav.removeOnDestinationChangedListener(listener) }
    }
    val balance = rememberLoaded("balance/${profile.orgId.value}/${profile.clientId.value}") { api.balance(profile.orgId, profile.clientId) }
    val open = { next: Section ->
        if (next == Section.PAYMENTS) {
            balance.second()
        }
        nav.navigate(next.route) {
            popUpTo(Section.HOME.route) { inclusive = next == Section.HOME }
            launchSingleTop = true
        }
    }
    val debt = (balance.first as? Loaded.Ready<ClientAppBalanceResponse>)?.value?.balance?.minorUnits?.let { it < 0 } == true
    Scaffold(
        containerColor = Palette.background,
        bottomBar = { Menu(section, debt, open) },
    ) { padding ->
        NavHost(nav, Section.HOME.route, Modifier.padding(padding)) {
            composable(Section.HOME.route) {
                ScreenColumn {
                    HomeScreen(
                        api,
                        profiles,
                        profile,
                        balance,
                        onPayments = { open(Section.PAYMENTS) },
                        onSchedule = { date -> nav.navigate(scheduleRoute(date)) { popUpTo(Section.HOME.route) } },
                        onVisits = { nav.navigate(Page.VISITS) },
                        onSwitcher = { nav.navigate(Page.SWITCHER) },
                    )
                }
            }
            composable("${Section.SCHEDULE.route}?date={date}") { entry ->
                val date = entry.arguments?.getString("date")?.let(LocalDate::parse)
                ScreenColumn { ScheduleScreen(api, profile, date) }
            }
            composable(Section.PAYMENTS.route) { ScreenColumn { PaymentsScreen(api, profile, balance) } }
            composable(Section.CHAT.route) { ScreenColumn { ChatScreen(profile) } }
            composable(Section.MORE.route) {
                ScreenColumn {
                    MoreScreen(
                        api,
                        onVisits = { nav.navigate(Page.VISITS) },
                        onDevices = { nav.navigate(Page.DEVICES) },
                        onPolicy = { nav.navigate(Page.POLICY) },
                        onSignedOut = app.client::signOut,
                    )
                }
            }
            composable(Page.VISITS) { ScreenColumn { VisitsScreen(api, profile, onBack = nav::popBackStack) } }
            composable(Page.DEVICES) { ScreenColumn { DevicesScreen(api, onBack = nav::popBackStack, onSignedOut = app.client::signOut) } }
            composable(Page.POLICY) { ScreenColumn { PolicyScreen(api, onBack = nav::popBackStack) } }
            composable(Page.SWITCHER) {
                ScreenColumn {
                    Switcher(
                        profiles,
                        profile,
                        onBack = nav::popBackStack,
                        onSelect = {
                            nav.popBackStack()
                            onSelect(it)
                        },
                        onInvitations = onInvitations,
                    )
                }
            }
        }
    }
}

/** Маршрут расписания на неделе даты [date]; `null` — текущая неделя. */
private fun scheduleRoute(date: LocalDate?) = if (date == null) Section.SCHEDULE.route else "${Section.SCHEDULE.route}?date=$date"

/** Пункт нижнего меню: раздел, значок и название для экранного диктора. */
private val MENU =
    listOf(
        Triple(Section.HOME, Icons.Filled.Home, R.string.menu_home),
        Triple(Section.SCHEDULE, Icons.Filled.DateRange, R.string.menu_schedule),
        Triple(Section.PAYMENTS, Icons.Filled.ShoppingCart, R.string.menu_payments),
        Triple(Section.CHAT, Icons.Filled.Email, R.string.menu_chat),
        Triple(Section.MORE, Icons.Filled.Menu, R.string.menu_more),
    )

/**
 * Парящее нижнее меню из значков: активный раздел [section] — морская капсула; [debt] — красная
 * точка на кошельке, повторённая в названии пункта. [onOpen] — открыть раздел.
 */
@Composable
private fun Menu(
    section: Section,
    debt: Boolean,
    onOpen: (Section) -> Unit,
) {
    Surface(
        Modifier.navigationBarsPadding().padding(horizontal = 14.dp, vertical = 12.dp).fillMaxWidth().height(66.dp).shadow(12.dp, RoundedCornerShape(33.dp)),
        shape = RoundedCornerShape(33.dp),
        color = Palette.surface,
        border = BorderStroke(1.dp, Palette.barBorder),
    ) {
        Row(horizontalArrangement = Arrangement.SpaceAround, verticalAlignment = Alignment.CenterVertically) {
            MENU.forEach { (item, icon, label) ->
                val dot = item == Section.PAYMENTS && debt
                val active = item == section
                val name = stringResource(if (dot) R.string.menu_paymentsDebt else label)
                IconButton(
                    onClick = { onOpen(item) },
                    modifier = Modifier.size(width = 56.dp, height = 44.dp),
                    colors =
                        IconButtonDefaults.iconButtonColors(
                            containerColor = if (active) Palette.accent else Color.Transparent,
                            contentColor = if (active) Color.White else Palette.muted,
                        ),
                ) {
                    BadgedBox(badge = { if (dot) Badge(containerColor = Palette.danger) }) {
                        Icon(icon, name)
                    }
                }
            }
        }
    }
}

/**
 * Выбор профиля: подключённые профили [profiles] по организациям, текущий [current] отмечен, и пункт
 * «Новые приглашения» со счётчиком, если они есть. [onBack] — назад на главную.
 */
@Composable
private fun Switcher(
    profiles: ClientAppProfilesResponse,
    current: ClientAppProfileSchema,
    onBack: () -> Unit,
    onSelect: (ClientAppProfileSchema) -> Unit,
    onInvitations: () -> Unit,
) {
    ScreenHead(stringResource(R.string.profiles_title), onBack)
    CabinetCard {
        profiles.profiles.groupBy { it.orgId }.values.forEach { inOrg ->
            Text(inOrg.first().orgName, style = MaterialTheme.typography.titleMedium)
            inOrg.forEach {
                val selected = it.orgId == current.orgId && it.clientId == current.clientId
                if (selected) {
                    Button({ onSelect(it) }, Modifier.fillMaxWidth()) { Text(it.clientName) }
                } else {
                    OutlinedButton({ onSelect(it) }, Modifier.fillMaxWidth()) { Text(it.clientName) }
                }
            }
        }
        if (profiles.newInvitations > 0) {
            OutlinedButton(onInvitations, Modifier.fillMaxWidth()) {
                Text(stringResource(R.string.profiles_newInvitations))
                Badge(Modifier.padding(start = 8.dp)) { Text(profiles.newInvitations.toString()) }
            }
        }
        Muted(stringResource(R.string.profiles_isolation))
    }
}

/**
 * «Вас пригласили»: неподключённые приглашения карточками организаций с «Подключить» и «Это не я».
 * [onChanged] — человек ответил на приглашение; [onBack] — вернуться, если есть куда. Каждый показ
 * [visit] загружает приглашения заново.
 */
@Composable
private fun Invitations(
    api: CabinetApi,
    visit: Int,
    onBack: (() -> Unit)?,
    onChanged: () -> Unit,
) {
    val (state, reload) = rememberLoaded("invitations/$visit") { api.invitations() }
    var error by remember { mutableStateOf<ApiError?>(null) }
    var busy by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val locale = LocalConfiguration.current.locales[0]
    val answer = { call: suspend (ClientAppInvitationRequest) -> ApiResult<Unit>, orgId: OrgId ->
        scope.launch {
            busy = true
            error = null
            val result = call(ClientAppInvitationRequest(orgId))
            busy = false
            when (result) {
                is ApiResult.Success -> onChanged()
                is ApiResult.Failure -> error = result.error
            }
        }
        Unit
    }
    if (onBack == null) {
        Title(stringResource(R.string.invitations_title))
    } else {
        BackHandler(onBack = onBack)
        ScreenHead(stringResource(R.string.invitations_title), onBack)
    }
    LoadedContent(state, reload) { invitations ->
        Muted(stringResource(R.string.invitations_hint))
        invitations.invitations.forEach {
            CabinetCard {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Avatar(it.orgName.take(1))
                    Column {
                        Text(it.orgName, style = MaterialTheme.typography.titleMedium)
                        val date = dayMonth(it.invitedAt.toLocalDateTime(TimeZone.currentSystemDefault()).date, locale)
                        Muted(
                            stringResource(R.string.invitations_invitedAt, date) + " · " +
                                pluralStringResource(R.plurals.invitations_clients, it.clientCount, it.clientCount),
                        )
                    }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button({ answer(api::connect, it.orgId) }, enabled = !busy) { Text(stringResource(R.string.invitations_connect)) }
                    OutlinedButton({ answer(api::notMe, it.orgId) }, enabled = !busy) { Text(stringResource(R.string.invitations_notMe)) }
                }
            }
        }
        error?.let { ErrorText(errorText(it)) }
    }
}

/** Круглая морская «аватарка» с буквами [letters]. */
@Composable
fun Avatar(letters: String) {
    Surface(Modifier.size(44.dp), shape = CircleShape, color = Palette.accentSoft) {
        Box(contentAlignment = Alignment.Center) { Text(letters, color = Palette.accent) }
    }
}
