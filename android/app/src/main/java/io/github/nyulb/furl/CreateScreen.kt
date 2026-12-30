package io.github.nyulb.furl

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextObfuscationMode
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedSecureTextField
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** Name, note, and how quick and how small, up to 5: `merits_of` in the app for the PC. */
class LevelWords(val name: Int, val note: Int, val quick: Int, val small: Int)
val LEVELS = listOf(
    LevelWords(R.string.level_fast, R.string.level_fast_note, 5, 2),
    LevelWords(R.string.level_balanced, R.string.level_balanced_note, 4, 3),
    LevelWords(R.string.level_maximum, R.string.level_maximum_note, 3, 4),
    LevelWords(R.string.level_ultra, R.string.level_ultra_note, 2, 5),
)
private const val SHOWN = 5

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun CreateScreen(draft: Draft, settings: Settings, back: () -> Unit, choosePlace: () -> Unit, addFiles: () -> Unit, addFolder: () -> Unit, create: () -> Unit) = LocalColors.current.let { c ->
    var all by remember(draft) { mutableStateOf(false) }
    var known by remember(draft) { mutableIntStateOf(0) }
    BoxWithConstraints(Modifier.fillMaxSize().safeDrawingPadding()) { Column(horizontalAlignment = Alignment.CenterHorizontally) {
        Row(Modifier.fillMaxWidth().padding(start = 4.dp, end = 20.dp, top = 4.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            IconButton(back) { Icon(Icons.Back, stringResource(R.string.back), tint = c.text1) }
            StillRoll(if (draft.items.isEmpty()) c.brandBands() else c.bandsOf(draft.stripes), 48, Modifier.padding(end = 14.dp))
            Column(Modifier.weight(1f)) {
                Text(stringResource(R.string.new_archive), color = c.text1, fontSize = 18.sp, fontWeight = FontWeight.SemiBold)
                Text(if (draft.items.isEmpty()) stringResource(R.string.choose_what) else filesText(draft.files) + " · " + size(draft.size), color = c.text2, fontSize = 13.sp)
            }
            if (draft.looking > 0) CircularProgressIndicator(Modifier.size(22.dp), color = c.accent, strokeWidth = 2.5.dp)
        }
        HorizontalDivider(color = c.line)
        val list = rememberLazyListState()
        // else the list holds on to the buttons below, and what is new lies above the screen
        LaunchedEffect(draft.items.size) { if (draft.items.size > known) list.animateScrollToItem(0); known = draft.items.size }
        val what: LazyListScope.() -> Unit = {
            val shown = if (all || draft.items.size <= SHOWN + 1) draft.items else draft.items.subList(0, SHOWN)
            items(shown.toList(), { it.uri.toString() }) { ChosenRow(it, Modifier.animateItem()) { draft.remove(it) } }
            if (shown.size < draft.items.size) item("more") {
                val more = draft.items.size - SHOWN
                Text(
                    stringResource(R.string.and_more, pluralStringResource(R.plurals.items, more, count(more))),
                    Modifier.fillMaxWidth().clickable { all = true }.padding(horizontal = 20.dp, vertical = 14.dp), color = c.accent, fontWeight = FontWeight.Medium,
                )
            }
            item("add") {
                Row(Modifier.padding(horizontal = 20.dp, vertical = 12.dp), Arrangement.spacedBy(10.dp)) {
                    SideButton(stringResource(R.string.add_files), Icons.of(Kind.Other), Modifier.weight(1f), addFiles)
                    SideButton(stringResource(R.string.add_folder), Icons.Folder, Modifier.weight(1f), addFolder)
                }
            }
            if (draft.items.isNotEmpty()) item("name") {
                OutlinedTextField(
                    draft.name, Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 6.dp), label = { Text(stringResource(R.string.name)) }, suffix = { Text(".furl", color = c.text2) },
                    lineLimits = TextFieldLineLimits.SingleLine, keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                )
            }
        }
        val how: LazyListScope.() -> Unit = {
            if (draft.items.isNotEmpty()) {
                item("level") {
                    Text(stringResource(R.string.level), Modifier.padding(horizontal = 20.dp, vertical = 6.dp), fontSize = 13.sp, fontWeight = FontWeight.SemiBold, color = c.text2)
                    LEVELS.take(if (settings.ultra) 4 else 3).forEachIndexed { i, words -> LevelCard(words, draft.level == i + 1) { draft.level = i + 1 } }
                }
                item("password") { Password(draft) }
                item("versions") { SwitchRow(stringResource(R.string.keep_versions), stringResource(R.string.keep_versions_note), draft.versions) { draft.versions = it } }
            }
        }
        if (this@BoxWithConstraints.isWide && draft.items.isNotEmpty()) Row(Modifier.weight(1f).widthIn(max = 1100.dp)) {
            LazyColumn(Modifier.weight(1f).fillMaxHeight(), list, content = what)
            LazyColumn(Modifier.weight(1f).fillMaxHeight(), content = how)
        } else LazyColumn(Modifier.weight(1f).widthIn(max = 640.dp).fillMaxWidth(), list) { what(); how() }
        // whoever types needs the room
        if (!WindowInsets.isImeVisible) {
            HorizontalDivider(color = c.line)
            Column(Modifier.fillMaxWidth().background(c.surface1).padding(start = 16.dp, end = 16.dp, bottom = 10.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                PlaceRow(settings, choosePlace)
                MainButton(stringResource(R.string.furl), Icons.Furl, Modifier.widthIn(max = 480.dp).fillMaxWidth(), draft.items.isNotEmpty() && draft.looking == 0, create)
            }
        }
    } }
}

@Composable
private fun ChosenRow(item: Chosen, modifier: Modifier, remove: () -> Unit) = LocalColors.current.let { c ->
    Row(modifier.fillMaxWidth().heightIn(min = 56.dp).padding(start = 20.dp, end = 8.dp), Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
        val kind = if (item.isFolder) null else item.all.first().kind
        Icon(Icons.of(kind), null, Modifier.size(24.dp), kind?.let { c.kinds[it.ordinal] } ?: c.text2)
        Column(Modifier.weight(1f)) {
            Text(item.name, color = c.text1, maxLines = 1, overflow = TextOverflow.MiddleEllipsis)
            Text(if (item.isFolder) filesText(item.files) + " · " + size(item.size) else size(item.size), color = c.text2, fontSize = 13.sp)
        }
        IconButton(remove) { Icon(Icons.Close, stringResource(R.string.remove, item.name), Modifier.size(18.dp), c.text3) }
    }
}

@Composable
fun LevelCard(words: LevelWords, chosen: Boolean, choose: () -> Unit) = LocalColors.current.let { c ->
    val shape = RoundedCornerShape(12.dp)
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 3.dp).clip(shape).background(if (chosen) c.accent.copy(alpha = 0.12f) else c.surface1)
            .border(BorderStroke(if (chosen) 1.5.dp else 1.dp, if (chosen) c.accent else c.line), shape).selectable(chosen, role = Role.RadioButton, onClick = choose)
            .heightIn(min = 58.dp).padding(horizontal = 14.dp, vertical = 8.dp),
        Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(stringResource(words.name), color = c.text1, fontWeight = FontWeight.SemiBold)
            Text(stringResource(words.note), color = c.text2, fontSize = 13.sp, lineHeight = 17.sp)
        }
        Column(verticalArrangement = Arrangement.spacedBy(4.dp), horizontalAlignment = Alignment.End) {
            Meter(stringResource(R.string.quick), words.quick)
            Meter(stringResource(R.string.small), words.small)
        }
    }
}
@Composable
private fun Meter(what: String, value: Int) = LocalColors.current.let { c ->
    Row(Modifier, Arrangement.spacedBy(3.dp), Alignment.CenterVertically) {
        Text(what, Modifier.padding(end = 4.dp), color = c.text3, fontSize = 11.sp, lineHeight = 13.sp)
        repeat(5) { Box(Modifier.width(9.dp).height(5.dp).background(if (it < value) c.accent else c.surface3, RoundedCornerShape(2.dp))) }
    }
}

@Composable
private fun Password(draft: Draft) {
    var visible by remember { mutableStateOf(false) }
    OutlinedSecureTextField(
        draft.password, Modifier.fillMaxWidth().padding(start = 20.dp, end = 20.dp, top = 12.dp, bottom = 16.dp), label = { Text(stringResource(R.string.password_optional)) },
        supportingText = if (draft.password.text.isEmpty()) null else ({ Text(stringResource(R.string.password_hint)) }),
        textObfuscationMode = if (visible) TextObfuscationMode.Visible else TextObfuscationMode.RevealLastTyped,
        trailingIcon = { IconButton({ visible = !visible }) { Icon(if (visible) Icons.Hide else Icons.Show, stringResource(if (visible) R.string.hide_password else R.string.show_password)) } },
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = ImeAction.Done),
    )
}
