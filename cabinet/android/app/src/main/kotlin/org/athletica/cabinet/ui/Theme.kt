package org.athletica.cabinet.ui

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** Палитра `client-app-style` — переменные `cabinet/web/src/styles.css`. */
object Palette {
    /** Морской цвет: кнопки, активный пункт меню. */
    val accent = Color(0xFF0E7490)

    /** Светлый морской: фон отметок. */
    val accentSoft = Color(0xFFDBF1F7)

    /** Молочный фон экрана. */
    val background = Color(0xFFF6F3EE)

    /** Белые карточки. */
    val surface = Color(0xFFFFFFFF)

    /** Основной текст. */
    val text = Color(0xFF0F172A)

    /** Второстепенный текст. */
    val muted = Color(0xFF5B6472)

    /** Разделители. */
    val line = Color(0xFFF0ECE6)

    /** Долг, отмена, удаление. */
    val danger = Color(0xFFB42318)

    /** Фон красной метки. */
    val dangerSoft = Color(0xFFFDE2DF)

    /** Фон жёлтой метки. */
    val warningSoft = Color(0xFFFEF0C7)

    /** Текст жёлтой метки. */
    val warningText = Color(0xFF7A4B00)

    /** Фон нейтральной метки. */
    val neutralSoft = Color(0xFFEEF0F2)

    /** Рамка нижнего меню. */
    val barBorder = Color(0xFFD9D2C6)
}

/** Тема Material 3 с цветами, формами и заголовками `client-app-style`. */
@Composable
fun CabinetTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme =
            lightColorScheme(
                primary = Palette.accent,
                onPrimary = Color.White,
                primaryContainer = Palette.accentSoft,
                onPrimaryContainer = Palette.text,
                secondaryContainer = Palette.accentSoft,
                background = Palette.background,
                onBackground = Palette.text,
                surface = Palette.surface,
                onSurface = Palette.text,
                onSurfaceVariant = Palette.muted,
                outline = Palette.barBorder,
                outlineVariant = Palette.line,
                error = Palette.danger,
            ),
        shapes =
            Shapes(
                small = RoundedCornerShape(999.dp),
                medium = RoundedCornerShape(28.dp),
                large = RoundedCornerShape(28.dp),
            ),
        typography =
            Typography(
                headlineMedium = TextStyle(fontSize = 26.sp, lineHeight = 32.sp, fontWeight = FontWeight.ExtraBold),
                titleMedium = TextStyle(fontSize = 16.sp, fontWeight = FontWeight.Bold),
            ),
        content = content,
    )
}
