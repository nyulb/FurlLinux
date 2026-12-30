package io.github.nyulb.furl

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.dp

/** The colours of the app for the PC, `gfx/theme.rs`. */
class FurlColors(
    val dark: Boolean, val bg: Color, val surface1: Color, val surface2: Color, val surface3: Color, val line: Color, val lineStrong: Color,
    val text1: Color, val text2: Color, val text3: Color, val accent: Color, val onAccent: Color, val good: Color, val warn: Color, val bad: Color,
    /** For icons, by kind ... */
    val kinds: List<Color>,
    /** ... and for large areas. */
    val ribbons: List<Color>,
    val rollCoral: Color, val rollCream: Color,
) {
    /** The underside of a ribbon. */
    val shade = { c: Color -> lerp(c, Color.Black.copy(alpha = c.alpha), if (dark) 0.30f else 0.22f) }
}
private fun colors(vararg rgb: Long) = rgb.map { Color(0xFF000000 or it) }
private fun color(rgb: Long) = Color(0xFF000000 or rgb)

private val DARK = colors(0x46C2AE, 0x62A3FF, 0xB394FF, 0xF4BD54, 0xFF7C9C, 0x8E9AA8).let { kinds ->
    FurlColors(
        true, color(0x0F1216), color(0x161B21), color(0x1F2730), color(0x2B3541), Color.White.copy(alpha = 0.09f), Color.White.copy(alpha = 0.20f),
        color(0xF2F4F7), color(0xA9B4C0), color(0x7E8A97), color(0xFF7A4D), color(0x1C0D06), color(0x4CC38A), color(0xF5B83D), color(0xFF6369),
        kinds, kinds, color(0xFF7A4D), color(0xFFE7D9),
    )
}
private val LIGHT = FurlColors(
    false, color(0xF6F4F1), color(0xFFFFFF), color(0xEFEBE6), color(0xE2DCD4), Color.Black.copy(alpha = 0.10f), Color.Black.copy(alpha = 0.24f),
    color(0x1A1D21), color(0x515963), color(0x747D88), color(0xD2451A), Color.White, color(0x18794E), color(0x9A6700), color(0xCD2B31),
    colors(0x178A78, 0x2368D1, 0x7447D6, 0xB47A06, 0xC9355B, 0x6B7683), colors(0x24A491, 0x3F82EB, 0x8D63E8, 0xDFA021, 0xE4557B, 0x8A96A3),
    color(0xF2683A), color(0xFFCBAF),
)
val LocalColors = staticCompositionLocalOf { DARK }

@Composable
fun FurlTheme(dark: Boolean, content: @Composable () -> Unit) {
    val c = if (dark) DARK else LIGHT
    val scheme = (if (c.dark) darkColorScheme() else lightColorScheme()).copy(
        primary = c.accent, onPrimary = c.onAccent, secondary = c.text2, background = c.bg, onBackground = c.text1, surface = c.bg, onSurface = c.text1,
        onSurfaceVariant = c.text2, surfaceContainerHigh = c.surface1, surfaceContainer = c.surface1, outline = c.lineStrong, outlineVariant = c.line, error = c.bad,
        secondaryContainer = c.surface2, onSecondaryContainer = c.text1,
    )
    CompositionLocalProvider(LocalColors provides c) { MaterialTheme(scheme, content = content) }
}

/** Icons of our own: lines on a grid of 24 x 24. */
object Icons {
    private fun icon(name: String, path: String) = lazy {
        ImageVector.Builder(name, 24.dp, 24.dp, 24f, 24f).addPath(
            addPathNodes(path), stroke = SolidColor(Color.Black), strokeLineWidth = 1.7f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round,
        ).build()
    }
    val Back by icon("back", "M20 12H4.5M11 5L4 12L11 19")
    val Close by icon("close", "M6 6L18 18M18 6L6 18")
    val Open by icon("open", "M3.5 19V6A1.5 1.5 0 0 1 5 4.5H9L11.5 7H18A1.5 1.5 0 0 1 19.500 8.5V10M3.5 19L6.3 11.200A1.700 1.700 0 0 1 7.900 10H21.500L18.700 18.200A1.700 1.700 0 0 1 17.100 19.500H4.500Z")
    val Unfurl by icon("unfurl", "M12 3.5V15M6.5 9.8L12 15.300L17.500 9.800M4.5 20.500H19.500")
    val Furl by icon("furl", "M20.500 19.500H12A7.500 7.500 0 1 1 19.500 12A5.500 5.500 0 0 1 14 17.500A4 4 0 0 1 10 13.500A2.500 2.500 0 0 1 12.500 11")
    val Share by icon("share", "M12 15V3.500M7.500 7.500L12 3.300L16.500 7.500M5 12V19.500H19V12")
    val Show by icon("show", "M2.500 12C5 7.500 8.300 5.500 12 5.500S19 7.500 21.500 12C19 16.500 15.700 18.500 12 18.500S5 16.500 2.500 12ZM15 12A3 3 0 1 1 9 12A3 3 0 1 1 15 12")
    val Hide by icon("hide", "M2.500 12C5 7.500 8.300 5.500 12 5.500S19 7.500 21.500 12C19 16.500 15.700 18.500 12 18.500S5 16.500 2.500 12ZM4.500 19.500L19.500 4.500")
    val Check by icon("check", "M4.500 12.500L9.800 17.800L19.500 6.800")
    val Next by icon("next", "M9.500 5.500L16 12L9.500 18.500")
    val Down by icon("down", "M5.500 9L12 15.500L18.500 9")
    val ArrowUp by icon("arrow up", "M12 19.500V5M6 11L12 5L18 11")
    val ArrowDown by icon("arrow down", "M12 4.500V19M6 13L12 19L18 13")
    val Add by icon("add", "M12 4.500V19.500M4.500 12H19.500")
    val Delete by icon("delete", "M4.500 6.500H19.500M9 6.500V4H15V6.500M6.500 6.500L7.300 20H16.700L17.500 6.500M10.200 10.500V16.500M13.800 10.500V16.500")
    val Folder by icon("folder", "M3.5 18V6.500A1.500 1.500 0 0 1 5 5H9.200L11.700 7.500H19A1.500 1.500 0 0 1 20.500 9V18A1.500 1.500 0 0 1 19 19.500H5A1.500 1.500 0 0 1 3.500 18Z")
    val Search by icon("search", "M15.500 15.500L20.500 20.500M17.500 10.500A7 7 0 1 1 3.500 10.500A7 7 0 1 1 17.500 10.500")
    val Settings by icon("settings", "M10.24 5.64L10.48 3.13L13.52 3.13L13.76 5.64L15.25 6.26L17.20 4.65L19.35 6.80L17.74 8.75L18.36 10.24L20.87 10.48L20.87 13.52L18.36 13.76L17.74 15.25L19.35 17.20L17.20 19.35L15.25 17.74L13.76 18.36L13.52 20.87L10.48 20.87L10.24 18.36L8.75 17.74L6.80 19.35L4.65 17.20L6.26 15.25L5.64 13.76L3.13 13.52L3.13 10.48L5.64 10.24L6.26 8.75L4.65 6.80L6.80 4.65L8.75 6.26ZM15 12A3 3 0 1 1 9 12A3 3 0 1 1 15 12")
    val Lock by icon("lock", "M6 10.500H18V20H6ZM8.500 10.500V7.500A3.500 3.500 0 0 1 15.500 7.500V10.500M12 14V16.500")
    private const val PAGE = "M6 20.500V3.500H13.500L18 8V20.500ZM13.500 3.500V8H18"
    val kinds by lazy {
        listOf(
            icon("text", "${PAGE}M9 12H15M9 15.500H15"),
            icon("code", "M8.500 7L3.500 12L8.500 17M15.500 7L20.500 12L15.500 17"),
            icon("program", "M4 5H20V19H4ZM4 9H20M7.500 13L9.500 14.700L7.500 16.400"),
            icon("picture", "M4 5H20V19H4ZM4 16L9 11.500L13 15.500L15.500 13.500L20 17M15.500 9A0.600 0.600 0 1 0 15.510 9"),
            icon("media", "M9 17.500V5.500L19 4V16M9 17.500A2.500 2.500 0 1 1 4 17.500A2.500 2.500 0 1 1 9 17.500M19 16A2.500 2.500 0 1 1 14 16A2.500 2.500 0 1 1 19 16"),
            icon("other", PAGE),
        ).map { it.value }
    }
    fun of(kind: Kind?) = if (kind == null) Folder else kinds[kind.ordinal]
}
