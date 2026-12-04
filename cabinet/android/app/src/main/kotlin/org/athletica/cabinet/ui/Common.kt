package org.athletica.cabinet.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowLeft
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import org.athletica.cabinet.R
import org.athletica.cabinet.api.generated.ApiError
import org.athletica.cabinet.api.generated.ApiResult

/** Состояние загрузки данных: ждём, ошибка или данные — как `Loaded` веба. */
sealed interface Loaded<out T> {
    /** Запрос идёт. */
    data object Loading : Loaded<Nothing>

    /** Запрос не удался с ошибкой [error]. */
    data class Failed(
        val error: ApiError,
    ) : Loaded<Nothing>

    /** Данные [value]. */
    data class Ready<T>(
        val value: T,
    ) : Loaded<T>
}

/** Данные вызова [load] в [state]; [reload] запрашивает их снова, отменяя прежний запрос. */
class LoadedViewModel<T>(
    private val load: suspend () -> ApiResult<T>,
) : ViewModel() {
    private val mutable = MutableStateFlow<Loaded<T>>(Loaded.Loading)

    /** Текущее состояние загрузки. */
    val state: StateFlow<Loaded<T>> = mutable

    private var job: Job? = null

    init {
        reload()
    }

    /** Запрашивает данные снова. */
    fun reload() {
        job?.cancel()
        job =
            viewModelScope.launch {
                mutable.value =
                    when (val result = load()) {
                        is ApiResult.Success -> Loaded.Ready(result.value)
                        is ApiResult.Failure -> Loaded.Failed(result.error)
                    }
            }
    }
}

/** Загрузка данных [load] экрана с ключом [key]: модель живёт, пока жив экран, и перезапрашивает их при смене ключа. */
@Composable
fun <T> rememberLoaded(
    key: String,
    load: suspend () -> ApiResult<T>,
): Pair<Loaded<T>, () -> Unit> {
    val model = viewModel(key = key) { LoadedViewModel(load) }
    val state by model.state.collectAsStateWithLifecycle()
    return state to model::reload
}

/** Текст ошибки API [error] для человека; бизнес-ошибку сервер уже перевёл на язык запроса. */
@Composable
fun errorText(error: ApiError): String =
    when (error) {
        is ApiError.Business -> error.message
        ApiError.Unauthenticated, ApiError.Unavailable -> stringResource(R.string.error_unavailable)
        is ApiError.Contract -> stringResource(R.string.error_contract)
    }

/** Состояние [state] загрузки: «Загрузка…», ошибка с повтором [onRetry] или содержимое [content]. */
@Composable
fun <T> LoadedContent(
    state: Loaded<T>,
    onRetry: () -> Unit,
    content: @Composable (T) -> Unit,
) {
    when (state) {
        Loaded.Loading -> Muted(stringResource(R.string.app_loading))
        is Loaded.Failed -> Failure(errorText(state.error), onRetry)
        is Loaded.Ready -> content(state.value)
    }
}

/** Ошибка загрузки [message] с повтором [onRetry]. */
@Composable
fun Failure(
    message: String,
    onRetry: () -> Unit,
) {
    CabinetCard {
        ErrorText(message)
        FilledTonalButton(onClick = onRetry) { Text(stringResource(R.string.app_retry)) }
    }
}

/** Белая карточка со скруглением 28 dp; [onClick] делает её нажимаемой. */
@Composable
fun CabinetCard(
    modifier: Modifier = Modifier,
    onClick: (() -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val colors = CardDefaults.cardColors(containerColor = Palette.surface)
    val inner = @Composable {
        Column(Modifier.fillMaxWidth().padding(20.dp), verticalArrangement = Arrangement.spacedBy(8.dp), content = content)
    }
    if (onClick == null) {
        Card(modifier.fillMaxWidth(), colors = colors) { inner() }
    } else {
        Card(onClick, modifier.fillMaxWidth(), colors = colors) { inner() }
    }
}

/** Заголовок раздела [title]. */
@Composable
fun Title(title: String) {
    Text(title, style = MaterialTheme.typography.headlineMedium)
}

/** Заголовок вложенного экрана [title] со стрелкой назад [onBack]. */
@Composable
fun ScreenHead(
    title: String,
    onBack: () -> Unit,
) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        IconButton(onClick = onBack) {
            Icon(Icons.AutoMirrored.Filled.KeyboardArrowLeft, stringResource(R.string.app_back))
        }
        Title(title)
    }
}

/** Второстепенный текст [text]. */
@Composable
fun Muted(
    text: String,
    modifier: Modifier = Modifier,
) {
    Text(text, modifier, color = Palette.muted, style = MaterialTheme.typography.bodyMedium)
}

/** Текст ошибки [text]. */
@Composable
fun ErrorText(text: String) {
    Text(text, color = Palette.danger, style = MaterialTheme.typography.bodyMedium)
}

/** Метка-«таблетка» [text]; [background] и [color] — её цвета. */
@Composable
fun Tag(
    text: String,
    background: Color = Palette.neutralSoft,
    color: Color = Palette.text,
) {
    Surface(color = background, shape = RoundedCornerShape(999.dp)) {
        Text(text, Modifier.padding(horizontal = 10.dp, vertical = 4.dp), color = color, style = MaterialTheme.typography.labelMedium)
    }
}
