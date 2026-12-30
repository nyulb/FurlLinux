package io.github.nyulb.furl

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.withContext

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun ArchiveScreen(furl: Furl, archive: Archive, mayWrite: (() -> Unit) -> Unit) = LocalColors.current.let { c ->
    val folder = furl.folder
    val field = furl.search
    var found by remember(archive, field) { mutableStateOf<Found?>(null) }
    val here = remember(archive, folder) { archive.itemsIn(folder) }
    val items = found?.items ?: here
    val chosen = items.filter { it.path in furl.chosen }
    BackHandler { furl.back() }
    if (field != null) LaunchedEffect(archive, field) {
        // old results stay until there are new ones, and what has gone from the list is no longer selected
        snapshotFlow { field.text.toString() }.collectLatest { typed ->
            val query = Query(typed)
            val new = if (query.isEmpty) null else withContext(Dispatchers.Default) { Found(query, archive.found(query)) }
            val visible = (new?.items ?: here).mapTo(HashSet()) { it.path }
            furl.chosen.retainAll(visible)
            found = new
        }
    }
    Column(Modifier.fillMaxSize().safeDrawingPadding()) {
        if (field != null) SearchField(field, chosen.size, furl::lookNoMore) { furl.chosen.clear() }
        else Row(Modifier.fillMaxWidth().padding(start = 4.dp, end = 4.dp, top = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            IconButton({ if (chosen.isEmpty()) { furl.enter(""); furl.back() } else furl.chosen.clear() }) {
                Icon(if (chosen.isEmpty()) Icons.Back else Icons.Close, stringResource(if (chosen.isEmpty()) R.string.back else R.string.select_none), tint = c.text1)
            }
            StillRoll(c.bandsOf(archive.stripes), 48, Modifier.padding(end = 14.dp))
            Column(Modifier.weight(1f)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(archive.name, Modifier.weight(1f, false), color = c.text1, fontSize = 18.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.MiddleEllipsis)
                    if (archive.about.encrypted) Icon(Icons.Lock, null, Modifier.padding(start = 6.dp).size(16.dp), c.text2)
                }
                val a = archive.about
                val smaller = smaller(a.unpacked, a.packed)
                val (files, all, packed) = Triple(filesText(a.files), size(a.unpacked), size(a.packed))
                Text(
                    if (smaller > 0) stringResource(R.string.summary_smaller, files, all, packed, smaller) else stringResource(R.string.summary, files, all, packed),
                    color = c.text2, fontSize = 13.sp, lineHeight = 17.sp,
                )
            }
            IconButton(furl::look) { Icon(Icons.Search, stringResource(R.string.search), tint = c.text1) }
        }
        if (field == null) KindBar(archive.shares, Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 10.dp).height(5.dp))
        if (archive.about.damaged) Text(archive.about.flaw.ifEmpty { stringResource(R.string.damaged) }, Modifier.padding(horizontal = 20.dp, vertical = 4.dp), color = c.warn, fontSize = 13.sp)
        if (found != null) Text(if (items.isEmpty()) "" else pluralStringResource(R.plurals.found, items.size, count(items.size)), Modifier.padding(horizontal = 20.dp, vertical = 8.dp), color = c.text2, fontSize = 13.sp)
        else if (folder.isNotEmpty()) Crumbs(archive.title, folder, furl::enter)
        HorizontalDivider(color = c.line)
        Box(Modifier.weight(1f)) {
            if (items.isEmpty()) Text(stringResource(if (found != null) R.string.nothing_found else R.string.empty_folder), Modifier.align(Alignment.Center), color = c.text2)
            LazyColumn(Modifier.fillMaxSize()) {
                items(items, { (if (it.isFolder) "d" else "f") + it.path }) { item ->
                    ItemRow(item, found?.query, item.path in furl.chosen, {
                        when {
                            chosen.isNotEmpty() -> furl.toggle(item)
                            item.isFolder -> furl.enter(item.path)
                            else -> furl.lookAt(archive, item)
                        }
                    }) { furl.toggle(item) }
                }
            }
        }
        // whoever types needs the room
        if (WindowInsets.isImeVisible) return@Column
        HorizontalDivider(color = c.line)
        Row(Modifier.fillMaxWidth().background(c.surface1).padding(horizontal = 16.dp, vertical = 10.dp), Arrangement.spacedBy(10.dp)) {
            // among results, the button means these and not all of the archive
            val meant = if (chosen.isEmpty() && found != null) items else chosen
            if (chosen.isEmpty() && found == null) SideButton(stringResource(R.string.test), Icons.Check, Modifier.weight(0.8f)) { furl.test(archive) }
            val what = if (meant.isEmpty()) stringResource(if (found == null) R.string.unfurl_all else R.string.unfurl) else stringResource(R.string.unfurl_some, pluralStringResource(R.plurals.items, meant.size, count(meant.size)))
            MainButton(what, Icons.Unfurl, Modifier.weight(1.4f), meant.isNotEmpty() || found == null) { mayWrite { furl.unfurl(archive, meant) } }
        }
    }
}

private class Found(val query: Query, val items: List<Item>)

@Composable
private fun SearchField(field: TextFieldState, chosen: Int, leave: () -> Unit, chooseNone: () -> Unit) = LocalColors.current.let { c ->
    val focus = remember { FocusRequester() }
    val keyboard = LocalSoftwareKeyboardController.current
    // not again for somebody who comes back from a job
    LaunchedEffect(field) { if (field.text.isEmpty()) focus.requestFocus() }
    Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        IconButton(if (chosen == 0) leave else chooseNone) { Icon(if (chosen == 0) Icons.Back else Icons.Close, stringResource(if (chosen == 0) R.string.back else R.string.select_none), tint = c.text1) }
        BasicTextField(
            field, Modifier.weight(1f).heightIn(min = 48.dp).focusRequester(focus), textStyle = TextStyle(c.text1, 18.sp), cursorBrush = SolidColor(c.accent), lineLimits = TextFieldLineLimits.SingleLine,
            keyboardOptions = KeyboardOptions(autoCorrectEnabled = false, imeAction = ImeAction.Search), onKeyboardAction = { keyboard?.hide() },
            decorator = { inner ->
                Box(Modifier.padding(horizontal = 6.dp), Alignment.CenterStart) {
                    if (field.text.isEmpty()) Text(stringResource(R.string.search_hint), color = c.text3, fontSize = 18.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    inner()
                }
            },
        )
        if (field.text.isNotEmpty()) IconButton({ field.clearText(); focus.requestFocus() }) { Icon(Icons.Close, stringResource(R.string.clear), Modifier.size(20.dp), c.text2) }
    }
}

/** What there is of each kind, in true proportion. */
@Composable
private fun KindBar(shares: List<Stripe>, modifier: Modifier) = LocalColors.current.let { c ->
    Canvas(modifier.clip(RoundedCornerShape(3.dp)).background(c.surface3)) {
        val gap = 1.5f * density
        var at = 0f
        for (s in shares) {
            val width = s.share * size.width
            drawRect(c.ribbons[s.kind.ordinal], Offset(at, 0f), Size(maxOf(width - gap, 1f), size.height))
            at += width
        }
    }
}

@Composable
private fun Crumbs(top: String, folder: String, enter: (String) -> Unit) = LocalColors.current.let { c ->
    val scroll = rememberScrollState()
    LaunchedEffect(folder, scroll.maxValue) { scroll.scrollTo(scroll.maxValue) }
    Row(Modifier.fillMaxWidth().horizontalScroll(scroll).padding(horizontal = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        val parts = folder.split('/')
        for (i in 0..parts.size) {
            if (i > 0) Icon(Icons.Next, null, Modifier.size(14.dp), c.text3)
            val here = i == parts.size
            Text(
                if (i == 0) top else parts[i - 1], Modifier.clip(RoundedCornerShape(8.dp)).clickable(!here) { enter(parts.take(i).joinToString("/")) }.padding(horizontal = 8.dp, vertical = 10.dp),
                color = if (here) c.text1 else c.text2, fontSize = 14.sp, fontWeight = if (here) FontWeight.SemiBold else null, maxLines = 1,
            )
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun ItemRow(item: Item, query: Query?, chosen: Boolean, open: () -> Unit, choose: () -> Unit) = LocalColors.current.let { c ->
    val touch = LocalHapticFeedback.current
    Row(
        Modifier.fillMaxWidth().background(if (chosen) c.accent.copy(alpha = 0.14f) else Color.Transparent)
            .combinedClickable(onLongClick = { touch.performHapticFeedback(HapticFeedbackType.LongPress); choose() }, onClick = open)
            .semantics { selected = chosen }.heightIn(min = 60.dp).padding(horizontal = 20.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        if (chosen) Box(Modifier.size(24.dp).background(c.accent, CircleShape), Alignment.Center) { Icon(Icons.Check, null, Modifier.size(16.dp), c.onAccent) }
        else Icon(Icons.of(item.kind), null, Modifier.size(24.dp), item.kind?.let { c.kinds[it.ordinal] } ?: c.text2)
        Column(Modifier.weight(1f)) {
            val name = remember(item, query, c) {
                val at = query?.highlight(item.name)
                buildAnnotatedString { append(item.name); if (at != null) addStyle(SpanStyle(c.accent, fontWeight = FontWeight.SemiBold), at.first, at.last + 1) }
            }
            Text(name, color = c.text1, maxLines = 1, overflow = TextOverflow.MiddleEllipsis)
            val where = if (query == null) "" else item.path.substringBeforeLast('/', "").let { if (it.isEmpty()) "" else " · $it" }
            Text((if (item.isFolder) filesText(item.files) + " · " + size(item.size) else size(item.size)) + where, color = c.text2, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.MiddleEllipsis)
        }
        if (item.isFolder) Icon(Icons.Next, null, Modifier.size(18.dp), c.text3)
    }
}
