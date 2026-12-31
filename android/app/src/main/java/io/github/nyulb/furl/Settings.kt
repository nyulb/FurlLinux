package io.github.nyulb.furl

import android.app.UiModeManager
import android.content.Context
import android.net.Uri
import android.os.Build
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

enum class Theme(val words: Int) { System(R.string.theme_system), Light(R.string.theme_light), Dark(R.string.theme_dark) }

/** What somebody has chosen for good. */
class Settings(private val context: Context) {
    private val kept = context.getSharedPreferences("settings", Context.MODE_PRIVATE)
    val processors = Runtime.getRuntime().availableProcessors()
    private var themeNow by mutableStateOf(Theme.entries.getOrElse(kept.getInt("theme", 0)) { Theme.System })
    private var levelNow by mutableStateOf(kept.getInt("level", 2).coerceIn(1, 4))
    private var ultraNow by mutableStateOf(kept.getBoolean("ultra", false))
    private var proveNow by mutableStateOf(kept.getBoolean("prove", false))
    private var threadsNow by mutableStateOf(kept.getInt("threads", 0).coerceIn(0, processors - 1))
    private var rememberNow by mutableStateOf(kept.getBoolean("remember", true))

    var theme get() = themeNow
        set(new) {
            themeNow = new
            kept.edit().putInt("theme", new.ordinal).apply()
            // for what the system shows before the app is there
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) context.getSystemService(UiModeManager::class.java)
                .setApplicationNightMode(when (new) { Theme.System -> UiModeManager.MODE_NIGHT_AUTO; Theme.Light -> UiModeManager.MODE_NIGHT_NO; Theme.Dark -> UiModeManager.MODE_NIGHT_YES })
        }
    /** That of a new archive, as the engine counts them. */
    var level get() = if (ultra) levelNow else minOf(levelNow, 3)
        set(new) { levelNow = new; kept.edit().putInt("level", new).apply() }
    /** Whether the experimental level is offered. */
    var ultra get() = ultraNow
        set(new) {
            // whoever switches it on again finds what they see now
            if (!new) level = level.coerceAtMost(3)
            ultraNow = new
            kept.edit().putBoolean("ultra", new).apply()
        }
    /** Whether new archives are unpacked once more before they count. */
    var prove get() = proveNow
        set(new) { proveNow = new; kept.edit().putBoolean("prove", new).apply() }
    /** How many of them may work, 0 for all. */
    var threads get() = threadsNow
        set(new) { threadsNow = if (new >= processors) 0 else new; kept.edit().putInt("threads", threadsNow).apply() }
    private var orderNow by mutableStateOf(Order(By.entries.getOrElse(kept.getInt("by", 0)) { By.Name }, kept.getBoolean("down", false)))
    /** How the contents of archives are sorted. */
    var order get() = orderNow
        set(new) { orderNow = new; kept.edit().putInt("by", new.by.ordinal).putBoolean("down", new.down).apply() }
    private fun placesNow() = kept.getString("places", "")!!.split('\n').filter { it.isNotEmpty() }.map(Uri::parse)
    private var placeNow by mutableStateOf(Place.of(kept.getString("place", "")!!.ifEmpty { null }?.let(Uri::parse)))
    /** Where archives go, and what comes out of them. */
    var place get() = placeNow
        set(new) {
            placeNow = new
            val edit = kept.edit().putString("place", new.tree?.toString().orEmpty())
            if (new.tree != null) edit.putString("places", (listOf(new.tree) + placesNow().filter { it != new.tree }).take(3).joinToString("\n"))
            edit.apply()
        }
    /** Furl's own, and those chosen last. */
    val places get() = listOf(Place.of(null)) + placesNow().map(Place::of)
    fun forgetPlaces() { place = Place.of(null); kept.edit().remove("places").apply() }
    /** Whether there is a list of recent archives. */
    var remember get() = rememberNow
        set(new) { rememberNow = new; kept.edit().putBoolean("remember", new).apply() }

    @Composable fun isDark() = when (theme) { Theme.System -> isSystemInDarkTheme(); Theme.Light -> false; Theme.Dark -> true }
}
