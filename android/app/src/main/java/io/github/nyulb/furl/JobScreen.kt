package io.github.nyulb.furl

import android.net.Uri
import android.view.HapticFeedbackConstants
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlinx.coroutines.delay

private const val RIPPLE = 3.2f
/** Seconds for the last curl to open, and for the ribbon to come to rest. */
private const val OPENS = 0.55f
private const val SWINGS = 1.6f

/** The carpet: it unrolls as the work goes on, and lies flat in the end. */
@Composable
private fun Carpet(job: Job, progress: () -> Float, modifier: Modifier) {
    val c = LocalColors.current
    val moves = motion()
    val bands = remember(job, c, job.state) {
        c.bandsOf(job.stripes).map { if (job.state == JobState.Failed || job.state == JobState.Cancelled) Band(lerp(it.color, c.surface3, 0.6f), it.share) else it }
    }
    val wind = remember(job) { Spring() }
    var frame by remember(job) { mutableLongStateOf(0L) }
    var since by remember(job) { mutableFloatStateOf(if (job.state == JobState.Finished) 100f else 0f) }
    LaunchedEffect(job, job.state) {
        var before = withFrameNanos { it }
        while (true) {
            val now = withFrameNanos { it }
            val dt = min((now - before) / 1e9f, 0.1f)
            before = now
            wind.target = if (job.state == JobState.Finished) 1f else progress()
            // the end of the ribbon is pulled in with a little too much force, and comes back
            if (moves) wind.step(dt, if (job.state == JobState.Finished) 15f else 9f, if (job.kind.furls && job.state == JobState.Finished) 0.68f else 1f) else wind.value = wind.target
            if (job.state == JobState.Finished) since += if (moves) dt else 100f
            if (abs(wind.value - wind.target) < 0.002f && abs(wind.speed) < 0.01f) wind.value = wind.target
            frame = now
            if (job.state != JobState.Running && since > SWINGS && abs(wind.value - wind.target) < 0.0004f) break
            if (job.state == JobState.Failed || job.state == JobState.Cancelled) break
        }
    }
    Canvas(modifier.clearAndSetSemantics {}) {
        frame // draws again whenever this has changed
        val w = size.width / density
        val h = size.height / density
        val outer = min(h * 0.36f, w * 0.27f)
        val roll = Roll.with(outer, 6.5f)
        // a little to the left, so that there is ribbon to see
        val ground = Offset(w * 0.40f, h * 0.5f + outer - roll.thickness / 2)
        val done = max(wind.value, 0f)
        inDp {
            if (job.kind == JobKind.Test) {
                // Nothing is unwound; what has been read lights up along the ribbon.
                val lit = ArrayList<Band>()
                var at = 0f
                for (b in bands) {
                    val to = at + b.share
                    val cut = done.coerceIn(at, to)
                    if (cut > at) lit += Band(b.color, cut - at)
                    if (to > cut) lit += Band(lerp(b.color, c.surface3, 0.8f), to - cut)
                    at = to
                }
                roll.draw(this, Offset(w / 2 - outer * 0.17f, ground.y), roll.rest, lit, c.shade, 1e6f, 0f)
                return@inDp
            }
            val slack = 1.6f - 1.2f * min(abs(wind.speed) / 0.25f, 1f)
            val span = (roll.rest - roll.start) * (if (job.kind.furls) done else min(done, 1f))
            val right = w + 20
            clipRect {
                if (job.kind.furls) roll.draw(this, ground, roll.start + span, bands, c.shade, right, RIPPLE * slack)
                else if (job.state != JobState.Finished) roll.draw(this, ground, roll.rest - span, bands, c.shade, right, RIPPLE * slack)
                else {
                    val t = (since / OPENS).coerceIn(0f, 1f).let { if (it < 0.5f) 4 * it * it * it else 1 - (2 - 2 * it).pow(3) / 2 }
                    val swing = (since / SWINGS).coerceIn(0f, 1f)
                    val width = min(w - 56, 620f)
                    // the finished ribbon lies in the middle of the screen
                    val middle = Offset(ground.x + (w / 2 - ground.x) * t, ground.y)
                    roll.drawUnfurl(this, t, max(roll.rest - span, roll.start), middle, width, h / 2 + 14, bands, c.shade, right, RIPPLE * slack, 16 * (1 - swing).pow(2), 11 * swing)
                }
            }
        }
    }
}

/** Instead of a number that would stand at 0 while the files are looked at. */
@Composable
private fun Preparing(moves: Boolean) = LocalColors.current.let { c ->
    val breath by rememberInfiniteTransition(label = "breath").animateFloat(1f, 0.45f, infiniteRepeatable(tween(900), RepeatMode.Reverse), label = "breath")
    Box(Modifier.heightIn(min = with(LocalDensity.current) { 64.sp.toDp() }), Alignment.Center) {
        Text(stringResource(R.string.preparing), Modifier.graphicsLayer { alpha = if (moves) breath else 1f }, fontSize = 30.sp, lineHeight = 36.sp, fontWeight = FontWeight.Light, color = c.text1)
    }
}

@Composable
fun JobScreen(job: Job, leave: () -> Unit, showFolder: (Uri) -> Unit, share: (Uri) -> Unit, askToNotify: () -> Unit) = LocalColors.current.let { c ->
    val context = LocalContext.current
    var at by remember(job) { mutableStateOf(Native.Progress(0, 0, 0, 0, 0, 0.0, "")) }
    var speed by remember(job) { mutableFloatStateOf(0f) }
    LaunchedEffect(job, job.state) {
        while (job.state == JobState.Running) {
            withFrameNanos { }
            // it may be over by now
            at = job.progress() ?: break
            if (at.seconds > 0.2) speed = (at.done / at.seconds).toFloat()
        }
    }
    val view = LocalView.current
    val began = remember(job) { job.state }
    LaunchedEffect(job.state) { if (job.state != began) view.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY) }
    LaunchedEffect(job) {
        delay(3000)
        if (job.state == JobState.Running) askToNotify()
    }
    // it glides where the engine jumps
    var shown by remember(job) { mutableFloatStateOf(0f) }
    LaunchedEffect(job, job.state) {
        var last = 0L
        while (job.state == JobState.Running) withFrameNanos {
            val passed = if (last == 0L) 0f else (it - last) / 1e9f
            last = it
            shown += (at.part() - shown) * min(passed * 6, 1f)
            if (at.part() - shown < 0.005f) shown = at.part()
        }
    }
    val moves = motion()

    TwoParts({ Carpet(job, { at.part() }, it) }) {
        Column(Modifier.heightIn(min = 230.dp).padding(horizontal = 24.dp).widthIn(max = 560.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            val stats = job.stats
            when (job.state) {
                JobState.Running -> {
                    if (at.hasBegun) Text("${(shown * 100).toInt()}%", fontSize = 60.sp, lineHeight = 64.sp, fontWeight = FontWeight.Light, color = c.text1)
                    else Preparing(moves && !job.paused)
                    Text(stringResource(job.kind.doing, job.what), color = c.text2, textAlign = TextAlign.Center, maxLines = 2, overflow = TextOverflow.Ellipsis)
                    Row(Modifier.fillMaxWidth().padding(top = 20.dp, bottom = 14.dp), Arrangement.SpaceEvenly) {
                        Number(if (speed > 0) size(speed.toLong()) + "/s" else "–", stringResource(R.string.speed))
                        Number(clock(at.seconds), stringResource(R.string.elapsed))
                        Number(job.left(at)?.let { clock(it + 0.5) } ?: "–", stringResource(R.string.left))
                    }
                    Text(if (at.isFinishing) stringResource(R.string.finishing) else at.current.substringAfterLast('/'), color = c.text3, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.MiddleEllipsis)
                }
                JobState.Finished -> {
                    Headline(if (job.kind == JobKind.Test) stringResource(R.string.everything_in_order) else stringResource(job.kind.doneIn, duration(context, job.seconds)))
                    val (files, all) = filesText(stats?.files ?: 0) to size(stats?.bytes ?: 0)
                    val text = when (job.kind) {
                        JobKind.Test -> stringResource(R.string.tested, files, all)
                        JobKind.Change, JobKind.Forget -> job.what
                        JobKind.Extract -> stringResource(R.string.extracted_to, files, all, job.folder)
                        JobKind.Create -> {
                            val less = smaller(stats?.bytes ?: 0, job.packed)
                            val sizes = if (less > 0) stringResource(R.string.summary_smaller, files, all, size(job.packed), less) else stringResource(R.string.summary, files, all, size(job.packed))
                            sizes + "\n" + stringResource(R.string.is_in, job.folder)
                        }
                    }
                    Text(text, color = c.text2, textAlign = TextAlign.Center, lineHeight = 22.sp)
                    if (stats?.diskFails == true) Warning(R.string.disk_fails)
                    if (stats?.memoryFails == true) Warning(R.string.memory_fails)
                    if (stats != null && stats.skippedCount > 0) Column(Modifier.padding(top = 14.dp).heightIn(max = 130.dp).verticalScroll(rememberScrollState())) {
                        Text(pluralStringResource(if (job.kind.furls) R.plurals.left_out else R.plurals.skipped, stats.skippedCount, count(stats.skippedCount)), color = c.warn, fontSize = 13.sp)
                        stats.skipped.forEach { Text(it.second, color = c.text2, fontSize = 13.sp) }
                    }
                }
                JobState.Cancelled -> {
                    Headline(stringResource(R.string.cancelled))
                    if (job.leftovers) Text(stringResource(R.string.cancelled_hint, job.folder), color = c.text2, textAlign = TextAlign.Center)
                }
                JobState.Failed -> {
                    Headline(stringResource(R.string.failed))
                    Text(job.error, color = c.text2, textAlign = TextAlign.Center)
                }
            }
            Spacer(Modifier.padding(top = 20.dp))
        }
        Row(Modifier.padding(horizontal = 20.dp, vertical = 14.dp).widthIn(max = 480.dp).fillMaxWidth(), Arrangement.spacedBy(10.dp)) {
            val equal = Modifier.weight(1f)
            when {
                job.state == JobState.Running -> {
                    SideButton(stringResource(R.string.cancel), null, equal, job::cancel)
                    SideButton(stringResource(if (job.paused) R.string.go_on else R.string.pause), null, equal) { job.pause(!job.paused) }
                }
                job.state == JobState.Finished && job.kind == JobKind.Create -> {
                    SideButton(stringResource(R.string.done), null, equal, leave)
                    MainButton(stringResource(R.string.share), Icons.Share, equal) { job.made?.let(share) }
                }
                job.state == JobState.Finished && job.kind == JobKind.Extract -> {
                    SideButton(stringResource(R.string.done), null, Modifier.weight(0.7f), leave)
                    MainButton(stringResource(R.string.show_in_folder), Icons.Open, Modifier.weight(1.3f)) { job.where?.let(showFolder) }
                }
                else -> MainButton(stringResource(R.string.done), null, equal, onClick = leave)
            }
        }
    }
}
@Composable
private fun Warning(words: Int) =
    Text(stringResource(words), Modifier.padding(top = 12.dp), color = LocalColors.current.warn, fontSize = 14.sp, lineHeight = 19.sp, textAlign = TextAlign.Center)
@Composable
private fun Headline(text: String) =
    Text(text, Modifier.padding(bottom = 8.dp), fontSize = 26.sp, lineHeight = 32.sp, fontWeight = FontWeight.SemiBold, color = LocalColors.current.text1, textAlign = TextAlign.Center)
@Composable
private fun Number(value: String, what: String) = Column(horizontalAlignment = Alignment.CenterHorizontally) {
    Text(value, color = LocalColors.current.text1, fontWeight = FontWeight.SemiBold)
    Text(what, color = LocalColors.current.text2, fontSize = 13.sp)
}
