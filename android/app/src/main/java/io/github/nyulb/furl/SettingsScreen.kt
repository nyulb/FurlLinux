package io.github.nyulb.furl

import android.app.StatusBarManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.util.Locale
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

const val HOME_OF_FURL = "https://github.com/rockenrooster/Furl"

@Composable
private fun Page(title: String, back: () -> Unit, content: @Composable ColumnScope.() -> Unit) = LocalColors.current.let { c ->
    Column(Modifier.fillMaxSize().safeDrawingPadding(), horizontalAlignment = Alignment.CenterHorizontally) {
        Row(Modifier.fillMaxWidth().heightIn(min = 60.dp).padding(start = 4.dp, end = 20.dp), verticalAlignment = Alignment.CenterVertically) {
            IconButton(back) { Icon(Icons.Back, stringResource(R.string.back), tint = c.text1) }
            Text(title, Modifier.padding(start = 6.dp).semantics { heading() }, color = c.text1, fontSize = 20.sp, fontWeight = FontWeight.SemiBold)
        }
        HorizontalDivider(color = c.line)
        content()
    }
}
@Composable
private fun Heading(text: String) =
    Text(text, Modifier.padding(start = 20.dp, end = 20.dp, top = 20.dp, bottom = 6.dp).semantics { heading() }, fontSize = 13.sp, fontWeight = FontWeight.SemiBold, color = LocalColors.current.text2)
/** Something that leads elsewhere. */
@Composable
private fun WayRow(text: String, note: String?, go: () -> Unit) = LocalColors.current.let { c ->
    Row(Modifier.fillMaxWidth().clickable(role = Role.Button, onClick = go).heightIn(min = 56.dp).padding(horizontal = 20.dp, vertical = 8.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(text, color = c.text1)
            if (note != null) Text(note, color = c.text2, fontSize = 13.sp, lineHeight = 17.sp)
        }
        Icon(Icons.Next, null, Modifier.size(18.dp), c.text3)
    }
}

@Composable
fun SettingsScreen(furl: Furl, start: (Intent) -> Unit) = LocalColors.current.let { c ->
    val settings = furl.settings
    val context = LocalContext.current
    Page(stringResource(R.string.settings), { furl.back() }) {
        Column(Modifier.widthIn(max = 640.dp).fillMaxWidth().verticalScroll(rememberScrollState()).padding(bottom = 16.dp)) {
            Heading(stringResource(R.string.theme))
            val shape = RoundedCornerShape(12.dp)
            Row(Modifier.padding(horizontal = 20.dp).fillMaxWidth().clip(shape).background(c.surface1).border(1.dp, c.line, shape).padding(4.dp), Arrangement.spacedBy(4.dp)) {
                for (theme in Theme.entries) {
                    val chosen = settings.theme == theme
                    Box(
                        Modifier.weight(1f).clip(RoundedCornerShape(9.dp)).background(if (chosen) c.accent else c.surface1).selectable(chosen, role = Role.RadioButton) { settings.theme = theme }
                            .heightIn(min = 48.dp).padding(horizontal = 4.dp, vertical = 6.dp), Alignment.Center,
                    ) { Text(stringResource(theme.words), color = if (chosen) c.onAccent else c.text1, fontWeight = FontWeight.SemiBold, textAlign = TextAlign.Center) }
                }
            }
            Heading(stringResource(R.string.default_level))
            LEVELS.take(if (settings.ultra) 4 else 3).forEachIndexed { i, words -> LevelCard(words, settings.level == i + 1) { settings.level = i + 1 } }
            HorizontalDivider(Modifier.padding(top = 18.dp), color = c.line)
            SwitchRow(stringResource(R.string.offer_ultra), stringResource(R.string.level_ultra_note), settings.ultra) { settings.ultra = it }
            SwitchRow(stringResource(R.string.prove), stringResource(R.string.prove_note), settings.prove) { settings.prove = it }
            if (settings.processors > 1) {
                val used = if (settings.threads == 0) settings.processors else settings.threads
                val words = if (used == settings.processors) stringResource(R.string.all_cores, count(used)) else stringResource(R.string.some_cores, count(used), count(settings.processors))
                val title = stringResource(R.string.processor_use)
                Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 20.dp, top = 8.dp), Arrangement.spacedBy(12.dp)) {
                    Text(title, Modifier.weight(1f), color = c.text1)
                    Text(words, color = c.text2)
                }
                @Suppress("DEPRECATION") // the new way wants a state of its own beside that of the settings
                Slider(
                    used.toFloat(), { settings.threads = it.roundToInt() }, Modifier.padding(horizontal = 20.dp).semantics { contentDescription = title; stateDescription = words },
                    valueRange = 1f..settings.processors.toFloat(), steps = settings.processors - 2,
                    colors = SliderDefaults.colors(c.accent, c.accent, c.onAccent.copy(alpha = 0.6f), c.surface3, c.text3),
                )
                Text(stringResource(R.string.processor_note), Modifier.padding(start = 20.dp, end = 20.dp, bottom = 8.dp), color = c.text2, fontSize = 13.sp, lineHeight = 17.sp)
            }
            SwitchRow(stringResource(R.string.remember), stringResource(R.string.remember_note), settings.remember) { furl.rememberArchives(it) }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                val locale = Locale.forLanguageTag(stringResource(R.string.language_tag))
                WayRow(stringResource(R.string.language), locale.getDisplayLanguage(locale).replaceFirstChar { it.titlecase(locale) }) {
                    start(Intent(android.provider.Settings.ACTION_APP_LOCALE_SETTINGS, Uri.fromParts("package", context.packageName, null)))
                }
            }
            // before Android 13 only the system itself could add one
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) WayRow(stringResource(R.string.tile), stringResource(R.string.tile_note)) {
                context.getSystemService(StatusBarManager::class.java).requestAddTileService(ComponentName(context, FurlTile::class.java), context.getString(R.string.new_archive), android.graphics.drawable.Icon.createWithResource(context, R.drawable.furl_note), context.mainExecutor) {
                    if (it == StatusBarManager.TILE_ADD_REQUEST_RESULT_TILE_ALREADY_ADDED) furl.message = context.getString(R.string.tile_is_there)
                }
            }
            WayRow(stringResource(R.string.notifications), stringResource(R.string.notifications_note)) {
                start(Intent(android.provider.Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(android.provider.Settings.EXTRA_APP_PACKAGE, context.packageName))
            }
            HorizontalDivider(color = c.line)
            WayRow(stringResource(R.string.about), stringResource(R.string.version, versionOf(context))) { furl.show(Screen.About) }
        }
    }
}
@Composable
fun SwitchRow(text: String, note: String, on: Boolean, change: (Boolean) -> Unit) = LocalColors.current.let { c ->
    Row(Modifier.fillMaxWidth().toggleable(on, role = Role.Switch, onValueChange = change).heightIn(min = 64.dp).padding(horizontal = 20.dp, vertical = 8.dp), Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(text, color = c.text1)
            Text(note, color = c.text2, fontSize = 13.sp, lineHeight = 17.sp)
        }
        Switch(on, null, colors = SwitchDefaults.colors(checkedThumbColor = c.onAccent, checkedTrackColor = c.accent, uncheckedThumbColor = c.text2, uncheckedTrackColor = c.surface2, uncheckedBorderColor = c.lineStrong))
    }
}
private fun versionOf(context: Context) = context.packageManager.getPackageInfo(context.packageName, 0).versionName.orEmpty()

@Composable
fun AboutScreen(furl: Furl, start: (Intent) -> Unit) = LocalColors.current.let { c ->
    val context = LocalContext.current
    Page(stringResource(R.string.about), { furl.back() }) {
        Column(Modifier.widthIn(max = 640.dp).fillMaxWidth().verticalScroll(rememberScrollState()).padding(bottom = 16.dp)) {
            Column(Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 28.dp), Arrangement.spacedBy(12.dp), Alignment.CenterHorizontally) {
                StillRoll(c.brandBands(), 96)
                Text("Furl", color = c.text1, fontSize = 26.sp, fontWeight = FontWeight.SemiBold)
                Text(stringResource(R.string.version, versionOf(context)), color = c.text2)
                Text(stringResource(R.string.about_text), color = c.text1, textAlign = TextAlign.Center)
                Text(stringResource(R.string.about_private), color = c.text2, textAlign = TextAlign.Center)
            }
            HorizontalDivider(color = c.line)
            WayRow(stringResource(R.string.home_of_furl), HOME_OF_FURL.removePrefix("https://")) { start(Intent(Intent.ACTION_VIEW, Uri.parse(HOME_OF_FURL))) }
            for (notice in Notice.entries) WayRow(stringResource(notice.words), null) { furl.show(Screen.Reading(notice)) }
        }
    }
}

/** Texts that come with the package; `Notices` in `build.gradle.kts` puts them there. */
enum class Notice(val words: Int, val file: String) {
    Furl(R.string.licence_furl, "LICENSE"), Others(R.string.licence_others, "THIRD-PARTY-NOTICES.md"), Apache(R.string.licence_apache, "Apache-2.0.txt")
}

@Composable
fun NoticeScreen(notice: Notice, back: () -> Unit) = LocalColors.current.let { c ->
    val context = LocalContext.current
    val parts by produceState(emptyList<Paragraph>(), notice) { value = withContext(Dispatchers.IO) { paragraphs(context.assets.open(notice.file).reader().use { it.readText() }) } }
    Page(stringResource(notice.words), back) {
        LazyColumn(Modifier.weight(1f).widthIn(max = 640.dp).fillMaxWidth().padding(horizontal = 20.dp)) {
            items(parts) { p ->
                when (p.style) {
                    Style.Heading -> Text(p.text, Modifier.padding(top = 20.dp, bottom = 4.dp).semantics { heading() }, color = c.text1, fontSize = 18.sp, fontWeight = FontWeight.SemiBold)
                    Style.Row -> Column(Modifier.padding(vertical = 6.dp)) {
                        val cells = remember(p) { p.text.split('\n') }
                        Text(cells[0], color = c.text1, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                        cells.drop(1).forEach { Text(it, color = c.text2, fontSize = 13.sp, lineHeight = 17.sp) }
                    }
                    Style.Plain -> Text(p.text, Modifier.padding(vertical = 6.dp), color = c.text2, fontSize = 14.sp, lineHeight = 20.sp)
                }
            }
        }
    }
}

enum class Style { Heading, Row, Plain }
class Paragraph(val style: Style, val text: String)
/** As much of Markdown as the notices have, with lines as long as the screen is wide. */
fun paragraphs(text: String): List<Paragraph> {
    val all = ArrayList<Paragraph>()
    val open = StringBuilder()
    val end = { if (open.isNotEmpty()) all += Paragraph(Style.Plain, open.toString()); open.clear() }
    val lines = text.replace("`", "").replace(Regex("<(https?://[^>]+)>"), "$1").lines().map { it.removePrefix(">").trim() }
    lines.forEachIndexed { i, line ->
        when {
            line.isEmpty() -> end()
            line.startsWith("#") -> { end(); all += Paragraph(Style.Heading, line.trimStart('#', ' ')) }
            line.startsWith("|") -> {
                end()
                // neither the head of a table nor the line below it
                val head = lines.getOrNull(i + 1)?.startsWith("|---") == true
                if (!head && !line.startsWith("|---")) all += Paragraph(Style.Row, line.trim('|').split(" | ").joinToString("\n") { it.trim() })
            }
            else -> {
                if (Regex("""(\d+\.|\([a-z]\)) .*""").matches(line)) end()
                if (open.isNotEmpty()) open.append(' ')
                open.append(line)
            }
        }
    }
    end()
    return all
}
