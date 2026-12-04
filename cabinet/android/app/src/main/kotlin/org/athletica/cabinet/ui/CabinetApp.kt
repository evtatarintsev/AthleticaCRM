package org.athletica.cabinet.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModelStore
import androidx.lifecycle.ViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.LocalViewModelStoreOwner
import kotlinx.coroutines.flow.map
import org.athletica.cabinet.CabinetApplication
import org.athletica.cabinet.cabinet.Cabinet
import org.athletica.cabinet.signin.SignInScreen

/**
 * Корень кабинета: вход по номеру, пока на устройстве нет сеанса, иначе разделы. Сеанс удаляется
 * выходом, удалением аккаунта или отказом в его продлении — тогда снова показывается вход.
 */
@Composable
fun CabinetApp(app: CabinetApplication) {
    val signedIn by remember { app.sessions.tokens.map { it != null } }.collectAsState(initial = null)
    Surface(Modifier.fillMaxSize(), color = Palette.background) {
        when (signedIn) {
            null -> Unit
            false ->
                key(false) {
                    SessionScope {
                        Screen(Modifier.safeDrawingPadding()) { SignInScreen(app.client.api, app.client::signIn) }
                    }
                }
            true -> key(true) { SessionScope { Cabinet(app) } }
        }
    }
}

/**
 * Модели экранов [content] живут, пока показан этот вход или этот сеанс: после выхода и входа в
 * другой аккаунт данные прежнего не показываются.
 */
@Composable
private fun SessionScope(content: @Composable () -> Unit) {
    val owner =
        remember {
            object : ViewModelStoreOwner {
                override val viewModelStore = ViewModelStore()
            }
        }
    DisposableEffect(owner) { onDispose { owner.viewModelStore.clear() } }
    CompositionLocalProvider(LocalViewModelStoreOwner provides owner, content = content)
}

/** Прокручиваемая колонка экрана с отступами 16 dp и [content]. */
@Composable
fun Screen(
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(
        modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
        content = content,
    )
}
