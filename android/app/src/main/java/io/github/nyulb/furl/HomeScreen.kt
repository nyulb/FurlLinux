package io.github.nyulb.furl

import android.text.format.DateUtils
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.flow.first
import kotlin.math.exp
import kotlin.math.max
import kotlin.math.min

/** The brand's ribbon, all the way across. It sways for a while when it appears, and when somebody strokes it. */
@Composable
private fun SwayingRibbon(modifier: Modifier) {
    val c = LocalColors.current
    var phase by remember { mutableFloatStateOf(0.6f) }
    var energy by remember { mutableFloatStateOf(1f) }
    val moves = motion()
    if (moves) LaunchedEffect(Unit) {
        while (true) {
            // nothing is drawn while it lies still
            snapshotFlow { energy > 0.004f }.first { it }
            var before = withFrameNanos { it }
            while (energy > 0.004f) {
                val now = withFrameNanos { it }
                val dt = min((now - before) / 1e9f, 0.1f)
                before = now
                phase += dt * (0.25f + 1.5f * energy) * min(energy * 4, 1f)
                energy *= exp(-dt * 0.45f)
            }
            energy = 0f
        }
    }
    val bands = remember(c) {
        val stripes = listOf(Kind.Picture, Kind.Media, Kind.Program, Kind.Code, Kind.Text).map { Band(c.ribbons[it.ordinal], 0.045f) }
        listOf(Band(c.rollCoral, 0.56f)) + stripes + Band(c.rollCoral, 0.215f)
    }
    Canvas(modifier.pointerInput(Unit) { detectDragGestures { _, by -> energy = min(energy + by.getDistance() / 900f, 1.4f) } }) {
        val (w, h) = size.width / density to size.height / density
        // on beyond a camera at the side as well
        inDp { drawRibbon(-80f, w + 80, h / 2, 18f, 6.5f + 2.5f * energy, max(w * 0.9f, 360f), phase, bands, c.shade) }
    }
}

@Composable
fun HomeScreen(furl: Furl, create: () -> Unit, open: () -> Unit) = LocalColors.current.let { c ->
    BoxWithConstraints(Modifier.fillMaxSize().safeDrawingPadding()) {
        // a phone that lies on its side has the list beside the rest
        val flat = maxHeight < 480.dp
        val list = furl.recent.isNotEmpty()
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp, top = if (flat) 0.dp else 4.dp, bottom = if (flat) 0.dp else 4.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                StillRoll(c.brandBands(), 28)
                Text(stringResource(R.string.app_name), Modifier.weight(1f), fontSize = 18.sp, fontWeight = FontWeight.SemiBold, color = c.text1)
                IconButton({ furl.show(Screen.Settings) }) { Icon(Icons.Settings, stringResource(R.string.settings), tint = c.text2) }
            }
            SwayingRibbon(Modifier.fillMaxWidth().height(if (flat) 48.dp else 72.dp))
            if (flat && list) Row(Modifier.weight(1f)) {
                Column(Modifier.weight(1f).fillMaxHeight(), Arrangement.SpaceBetween, Alignment.CenterHorizontally) {
                    Welcome()
                    Actions(create, open)
                }
                RecentList(furl, Modifier.weight(1f))
            } else {
                if (!list) Spacer(Modifier.weight(0.6f))
                Welcome()
                if (list) RecentList(furl, Modifier.weight(1f)) else Spacer(Modifier.weight(1f))
                // within reach of the thumb
                Actions(create, open)
            }
        }
    }
}
@Composable
private fun Actions(create: () -> Unit, open: () -> Unit) =
    Row(Modifier.padding(horizontal = 20.dp, vertical = 14.dp).widthIn(max = 480.dp).fillMaxWidth(), Arrangement.spacedBy(10.dp)) {
        SideButton(stringResource(R.string.open), Icons.Open, Modifier.weight(1f), open)
        MainButton(stringResource(R.string.furl), Icons.Furl, Modifier.weight(1.2f), onClick = create)
    }
@Composable
private fun Welcome() = LocalColors.current.let { c ->
    Column(Modifier.padding(start = 24.dp, end = 24.dp, top = 20.dp, bottom = 20.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Text(stringResource(R.string.home_title), fontSize = 26.sp, lineHeight = 32.sp, fontWeight = FontWeight.SemiBold, color = c.text1, textAlign = TextAlign.Center)
        Text(stringResource(R.string.home_hint), Modifier.padding(top = 6.dp), color = c.text2, textAlign = TextAlign.Center)
    }
}
@Composable
private fun RecentList(furl: Furl, modifier: Modifier) = Column(modifier.widthIn(max = 640.dp)) {
    Text(stringResource(R.string.recent), Modifier.padding(horizontal = 24.dp, vertical = 8.dp), fontSize = 13.sp, fontWeight = FontWeight.SemiBold, color = LocalColors.current.text2)
    LazyColumn(Modifier.fillMaxSize()) {
        items(furl.recent, { it.source }) { RecentRow(it, { furl.open(it.source, it.name, "") }) { furl.forget(it) } }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun RecentRow(r: Recent, open: () -> Unit, forget: () -> Unit) = LocalColors.current.let { c ->
    var menu by remember { mutableStateOf(false) }
    Box {
        Row(
            Modifier.fillMaxWidth().combinedClickable(onLongClick = { menu = true }, onClick = open).heightIn(min = 64.dp).padding(horizontal = 24.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            StillRoll(c.bandsOf(r.stripes), 32)
            Column(Modifier.weight(1f)) {
                Text(r.name, color = c.text1, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.MiddleEllipsis)
                val less = if (r.smaller > 0) " · " + stringResource(R.string.smaller, r.smaller) else ""
                Text(size(r.packed) + less, color = c.text2, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            Text(DateUtils.getRelativeTimeSpanString(r.at, System.currentTimeMillis(), DateUtils.DAY_IN_MILLIS).toString(), color = c.text3, fontSize = 13.sp)
        }
        DropdownMenu(menu, { menu = false }) { DropdownMenuItem({ Text(stringResource(R.string.forget)) }, { menu = false; forget() }) }
    }
}

@Composable
fun StillRoll(bands: List<Band>, size: Int, modifier: Modifier = Modifier) {
    val shade = LocalColors.current.shade
    val roll = remember(size) { Roll.fitted(size.toFloat()) }
    Canvas(modifier.size(size.dp)) { inDp { roll.drawStill(this, size.toFloat(), bands, shade) } }
}

@Composable
fun OpeningScreen(name: String, cancel: () -> Unit) = LocalColors.current.let { c ->
    Column(Modifier.fillMaxSize().safeDrawingPadding().padding(24.dp), Arrangement.Center, Alignment.CenterHorizontally) {
        StillRoll(c.brandBands(), 96)
        Text(stringResource(R.string.opening, name), Modifier.padding(top = 28.dp, bottom = 20.dp), color = c.text1, textAlign = TextAlign.Center)
        CircularProgressIndicator(Modifier.size(28.dp), color = c.accent, strokeWidth = 3.dp)
        TextButton(cancel, Modifier.padding(top = 20.dp)) { Text(stringResource(R.string.cancel)) }
    }
}
