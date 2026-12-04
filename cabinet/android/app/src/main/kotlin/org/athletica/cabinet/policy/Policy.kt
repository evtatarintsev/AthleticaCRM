package org.athletica.cabinet.policy

import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import org.athletica.cabinet.R
import org.athletica.cabinet.api.generated.CabinetApi
import org.athletica.cabinet.ui.CabinetCard
import org.athletica.cabinet.ui.LoadedContent
import org.athletica.cabinet.ui.Markdown
import org.athletica.cabinet.ui.ScreenHead
import org.athletica.cabinet.ui.rememberLoaded

/**
 * Политика обработки персональных данных: текст с сервера, доступен и до входа. [onBack] — вернуться
 * туда, откуда открыт («Ещё» или шаг условий при входе).
 */
@Composable
fun PolicyScreen(
    api: CabinetApi,
    onBack: () -> Unit,
) {
    val (state, reload) = rememberLoaded("policy") { api.privacyPolicy() }
    ScreenHead(stringResource(R.string.policy_title), onBack)
    LoadedContent(state, reload) { CabinetCard { Markdown(it.markdown) } }
}
