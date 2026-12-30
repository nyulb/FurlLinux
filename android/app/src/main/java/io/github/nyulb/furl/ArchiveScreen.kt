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
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.material3.VerticalDivider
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
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.withContext

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun ArchiveScreen(furl: Furl, archive: Archive, mayWrite: (() -> Unit) -> Unit, choosePlace: () -> Unit, addFiles: () -> Unit, addFolder: () -> Unit) = LocalColors.current.let { c ->
    val folder = furl.folder
    val field = furl.search
    var found by remember(archive, field) { mutableStateOf<Found?>(null) }
    val order = furl.settings.order
    val here = remember(archive, folder, order) { order.of(archive.itemsIn(folder)) }
    val items = found?.items ?: here
    val chosen = items.filter { it.path in furl.chosen }
    // an errand: the archive stays on screen, but it is closed at the moment
    val busy = furl.job != null || furl.looking
    var versions by remember(archive) { mutableStateOf(false) }
    var adds by remember { mutableStateOf(false) }
    BackHandler { if (!busy) furl.back() }
    if (versions) VersionsSheet(archive, { versions = false }, { versions = false; furl.show(archive, it) }) { versions = false; mayWrite { furl.forgetVersion(archive, it) } }
    if (field != null) LaunchedEffect(archive, field, order) {
        // old results stay until there are new ones, and what has gone from the list is no longer selected
        snapshotFlow { field.text.toString() }.collectLatest { typed ->
            val query = Query(typed)
            val new = if (query.isEmpty) null else withContext(Dispatchers.Default) { Found(query, order.of(archive.found(query))) }
            val visible = (new?.items ?: here).mapTo(HashSet()) { it.path }
            furl.chosen.retainAll(visible)
            found = new
        }
    }
    val head = @Composable {
        Row(Modifier.fillMaxWidth().padding(start = 4.dp, end = 4.dp, top = 4.dp), verticalAlignment = Alignment.CenterVertically) {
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
            if (field == null) IconButton(furl::look) { Icon(Icons.Search, stringResource(R.string.search), tint = c.text1) }
        }
    }
    val kinds = @Composable { KindBar(archive.shares, Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 10.dp).height(5.dp)) }
    val notes = @Composable {
        if (archive.about.versions.isNotEmpty()) VersionRow(archive) { versions = true }
        if (archive.about.damaged) Text(archive.about.flaw.ifEmpty { stringResource(R.string.damaged) }, Modifier.padding(horizontal = 20.dp, vertical = 4.dp), color = c.warn, fontSize = 13.sp)
    }
    /** Where somebody is, and how the list is sorted. */
    val way = @Composable {
        Row(Modifier.fillMaxWidth().padding(end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            if (found != null) Text(if (items.isEmpty()) "" else pluralStringResource(R.plurals.found, items.size, count(items.size)), Modifier.weight(1f).padding(horizontal = 20.dp, vertical = 8.dp), color = c.text2, fontSize = 13.sp)
            else Crumbs(archive.title, folder, Modifier.weight(1f), furl::enter)
            SortButton(furl.settings.order, furl::sortBy)
        }
    }
    val list = @Composable {
        Box(Modifier.fillMaxSize()) {
            if (items.isEmpty()) Text(stringResource(if (found != null) R.string.nothing_found else R.string.empty_folder), Modifier.align(Alignment.Center), color = c.text2)
            val place = if (found == null) furl.listOf(folder) else remember(found) { LazyListState() }
            LaunchedEffect(archive, items) {
                val at = furl.newest?.let { new -> items.indexOfFirst { it.path == new } } ?: return@LaunchedEffect
                furl.newest = null
                if (at >= 0 && place.layoutInfo.visibleItemsInfo.none { it.index == at }) place.animateScrollToItem(at)
            }
            LazyColumn(Modifier.fillMaxSize(), place) {
                items(items, { (if (it.isFolder) "d" else "f") + it.path }) { item ->
                    ItemRow(archive, item, found?.query, order.by == By.Modified, item.path in furl.chosen, {
                        when {
                            busy -> {}
                            chosen.isNotEmpty() -> furl.toggle(item)
                            item.isFolder -> furl.enter(item.path)
                            item.isShown -> furl.lookThrough(archive, items.filter { it.isShown }, item)
                            else -> furl.lookAt(archive, item)
                        }
                    }) { if (!busy) furl.toggle(item) }
                }
            }
            // over the list, which stays where it is
            if (busy) LinearProgressIndicator(Modifier.fillMaxWidth().height(2.dp), c.accent, c.surface3)
        }
    }
    val actions = @Composable {
        Box(Modifier.fillMaxWidth(), Alignment.Center) { PlaceRow(furl.settings, choosePlace) }
        Row(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, bottom = 10.dp), Arrangement.spacedBy(10.dp)) {
            // among results, the button means these and not all of the archive
            val meant = if (chosen.isEmpty() && found != null) items else chosen
            if (archive.isLatest) {
                if (chosen.isNotEmpty()) IconSideButton(stringResource(R.string.delete), Icons.Delete, !busy) { mayWrite { furl.delete(archive, chosen) } }
                else if (found == null) Box {
                    IconSideButton(stringResource(R.string.add), Icons.Add, !busy) { adds = true }
                    DropdownMenu(adds, { adds = false }, containerColor = c.surface2) {
                        DropdownMenuItem({ Text(stringResource(R.string.add_files_here), color = c.text1) }, { adds = false; mayWrite(addFiles) }, leadingIcon = { Icon(Icons.of(Kind.Other), null, Modifier.size(20.dp), c.text2) })
                        DropdownMenuItem({ Text(stringResource(R.string.add_folder_here), color = c.text1) }, { adds = false; mayWrite(addFolder) }, leadingIcon = { Icon(Icons.Folder, null, Modifier.size(20.dp), c.text2) })
                    }
                }
            }
            if (chosen.isEmpty() && found == null) SideButton(stringResource(R.string.test), null, Modifier.weight(1f)) { furl.test(archive) }
            val what = if (meant.isEmpty()) stringResource(if (found == null) R.string.unfurl_all else R.string.unfurl) else stringResource(R.string.unfurl_some, pluralStringResource(R.plurals.items, meant.size, count(meant.size)))
            MainButton(what, Icons.Unfurl, Modifier.weight(1.4f), !busy && (meant.isNotEmpty() || found == null)) { mayWrite { furl.unfurl(archive, meant) } }
        }    }
    BoxWithConstraints(Modifier.fillMaxSize().safeDrawingPadding()) {
        // whoever types needs the room
        val typing = WindowInsets.isImeVisible
        val tall = maxHeight >= 600.dp
        if (isWide) Row {
            Column(Modifier.width(360.dp).fillMaxHeight().background(c.surface1)) {
                head()
                kinds()
                notes()
                if (tall) Legend(archive.shares, Modifier.weight(1f)) else Spacer(Modifier.weight(1f))
                if (!typing) actions()
            }
            VerticalDivider(color = c.line)
            Column(Modifier.weight(1f)) {
                if (field != null) SearchField(field, chosen.size, furl::lookNoMore) { furl.chosen.clear() }
                way()
                HorizontalDivider(color = c.line)
                list()
            }
        } else Column {
            if (field != null) SearchField(field, chosen.size, furl::lookNoMore) { furl.chosen.clear() }
            else {
                head()
                kinds()
                notes()
            }
            way()
            HorizontalDivider(color = c.line)
            Box(Modifier.weight(1f)) { list() }
            if (typing) return@Column
            HorizontalDivider(color = c.line)
            Column(Modifier.background(c.surface1)) { actions() }
        }
    }
}

/** The colours of the bar in words, where there is room for them. */
@Composable
private fun Legend(shares: List<Stripe>, modifier: Modifier) = LocalColors.current.let { c ->
    Column(modifier.verticalScroll(rememberScrollState()).padding(horizontal = 20.dp, vertical = 8.dp)) {
        for (s in shares) Row(Modifier.fillMaxWidth().padding(vertical = 7.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            Icon(Icons.of(s.kind), null, Modifier.size(20.dp), c.kinds[s.kind.ordinal])
            Text(stringResource(s.kind.words), Modifier.weight(1f), color = c.text1, fontSize = 14.sp)
            Text(if (s.share < 0.01f) "<" + percent(1) else percent((s.share * 100).roundToInt()), color = c.text2, fontSize = 14.sp)
        }
    }
}

@Composable
private fun SortButton(order: Order, sort: (By) -> Unit) = LocalColors.current.let { c ->
    var open by remember { mutableStateOf(false) }
    val how = stringResource(if (order.down) R.string.descending else R.string.ascending)
    val arrow = if (order.down) Icons.ArrowDown else Icons.ArrowUp
    Box {
        val by = stringResource(order.by.words)
        val says = stringResource(R.string.sorted_by, by)
        Row(
            Modifier.clip(RoundedCornerShape(8.dp)).clickable(role = Role.Button) { open = true }.semantics(true) { contentDescription = says; stateDescription = how }.heightIn(min = 44.dp).padding(horizontal = 12.dp),
            Arrangement.spacedBy(5.dp), Alignment.CenterVertically,
        ) {
            Text(by, Modifier.clearAndSetSemantics { }, color = c.text2, fontSize = 14.sp)
            Icon(arrow, null, Modifier.size(15.dp), c.text2)
        }
        DropdownMenu(open, { open = false }, containerColor = c.surface2) {
            // it stays open, so that a second tap turns the order round
            for (one in By.entries) DropdownMenuItem(
                { Text(stringResource(one.words), color = c.text1) }, { sort(one) }, Modifier.semantics { selected = one == order.by; if (one == order.by) stateDescription = how },
                trailingIcon = { if (one == order.by) Icon(arrow, null, Modifier.size(18.dp), c.accent) },
            )
        }
    }
}

/** Which of its states this is, for an archive that keeps them. */
@Composable
private fun VersionRow(archive: Archive, open: () -> Unit) = LocalColors.current.let { c ->
    val about = archive.about
    val now = about.versions.find { it.number == about.version }
    Row(
        Modifier.fillMaxWidth().background(if (archive.isLatest) Color.Transparent else c.warn.copy(alpha = 0.14f)).clickable(role = Role.Button, onClick = open).heightIn(min = 44.dp).padding(horizontal = 20.dp, vertical = 6.dp),
        Arrangement.spacedBy(8.dp), Alignment.CenterVertically,
    ) {
        val text = if (archive.isLatest || now == null) pluralStringResource(R.plurals.versions, about.versions.size, count(about.versions.size))
        else stringResource(R.string.old_version, count(now.number), moment(now.created))
        Text(text, Modifier.weight(1f), color = if (archive.isLatest) c.text2 else c.text1, fontSize = 14.sp, lineHeight = 18.sp)
        Icon(Icons.Next, null, Modifier.size(16.dp), c.text3)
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
private fun Crumbs(top: String, folder: String, modifier: Modifier, enter: (String) -> Unit) = LocalColors.current.let { c ->
    val scroll = rememberScrollState()
    LaunchedEffect(folder, scroll.maxValue) { scroll.scrollTo(scroll.maxValue) }
    Row(modifier.horizontalScroll(scroll).padding(horizontal = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        val parts = if (folder.isEmpty()) emptyList() else folder.split('/')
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
private fun ItemRow(archive: Archive, item: Item, query: Query?, dated: Boolean, chosen: Boolean, open: () -> Unit, choose: () -> Unit) = LocalColors.current.let { c ->
    val touch = LocalHapticFeedback.current
    Row(
        Modifier.fillMaxWidth().background(if (chosen) c.accent.copy(alpha = 0.14f) else Color.Transparent)
            .combinedClickable(onLongClick = { touch.performHapticFeedback(HapticFeedbackType.LongPress); choose() }, onClick = open)
            .semantics { selected = chosen }.heightIn(min = 60.dp).padding(start = 12.dp, end = 20.dp, top = 8.dp, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(Modifier.size(40.dp), Alignment.Center) {
            if (chosen) Box(Modifier.size(24.dp).background(c.accent, CircleShape), Alignment.Center) { Icon(Icons.Check, null, Modifier.size(16.dp), c.onAccent) }
            else Small(archive, item)
        }
        Column(Modifier.weight(1f)) {
            val name = remember(item, query, c) {
                val at = query?.highlight(item.name)
                buildAnnotatedString { append(item.name); if (at != null) addStyle(SpanStyle(c.accent, fontWeight = FontWeight.SemiBold), at.first, at.last + 1) }
            }
            Text(name, color = c.text1, maxLines = 1, overflow = TextOverflow.MiddleEllipsis)
            val where = if (query == null) "" else item.path.substringBeforeLast('/', "").let { if (it.isEmpty()) "" else " · $it" }
            val date = if (dated && item.modified != 0L) " · " + remember(item) { moment(item.modified) } else ""
            Text((if (item.isFolder) filesText(item.files) + " · " + size(item.size) else size(item.size)) + date + where, color = c.text2, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.MiddleEllipsis)
        }
        if (item.isFolder) Icon(Icons.Next, null, Modifier.size(18.dp), c.text3)
    }
}
