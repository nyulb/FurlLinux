package io.github.nyulb.furl

import android.graphics.ImageDecoder
import android.os.Build
import android.util.LruCache
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.VectorConverter
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.unit.toSize
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sqrt

/** What the system can show. */
private val SHOWN = setOf("jpg", "jpeg", "png", "webp", "gif", "bmp", "heic", "heif") + if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) setOf("avif") else setOf()
/** Whoever claims to be larger is not taken into memory for a look. */
private const val LARGEST = 64L shl 20
val Item.isShown get() = index != null && size in 1..LARGEST && name.substringAfterLast('.', "").lowercase() in SHOWN

/** Pictures straight out of the archive; nothing gets onto the disk. */
object Pictures {
    /** The engine takes all processors for each of them anyway. */
    @OptIn(kotlinx.coroutines.ExperimentalCoroutinesApi::class)
    private val turn = Dispatchers.IO.limitedParallelism(1)
    private val small = object : LruCache<Pair<Long, Int>, ImageBitmap>(24 shl 20) {
        override fun sizeOf(key: Pair<Long, Int>, value: ImageBitmap) = value.width * value.height * 4
    }
    /** For a list, so that `edge` is covered in both directions. */
    suspend fun small(archive: Archive, item: Item, edge: Int): ImageBitmap? {
        val key = archive.about.handle to item.index!!
        small[key]?.let { return it }
        // whoever only flies past needs none
        delay(60)
        return load(archive, item) { w, h -> max(edge.toFloat() / w, edge.toFloat() / h) }?.also { small.put(key, it) }
    }
    fun known(archive: Archive, item: Item): ImageBitmap? = small[archive.about.handle to item.index!!]
    /** Large enough to look closer, and never so large that the memory of a phone would not do. */
    suspend fun large(archive: Archive, item: Item) = load(archive, item) { w, h -> min(sqrt(12e6 / (w.toDouble() * h)).toFloat(), 4096f / max(w, h)) }

    private suspend fun load(archive: Archive, item: Item, scale: (Int, Int) -> Float): ImageBitmap? = withContext(turn) {
        runCatching {
            val source = ImageDecoder.createSource(Native.read(archive.about.handle, item.index!!, LARGEST).slice())
            ImageDecoder.decodeBitmap(source) { decoder, info, _ ->
                val by = min(scale(info.size.width, info.size.height), 1f)
                decoder.setTargetSize(max((info.size.width * by).toInt(), 1), max((info.size.height * by).toInt(), 1))
                // a damaged one is better than none
                decoder.setOnPartialImageListener { true }
            }.asImageBitmap()
        }.getOrNull()
    }
}

/** One picture after the other, over the whole screen. */
@Composable
fun LookScreen(furl: Furl, look: Screen.Look, mayWrite: (() -> Unit) -> Unit) {
    val pager = rememberPagerState(look.first) { look.items.size }
    var words by remember { mutableStateOf(true) }
    var closer by remember { mutableStateOf(false) }
    val item = look.items[pager.currentPage]
    BackHandler { furl.back() }
    Box(Modifier.fillMaxSize().background(Color.Black)) {
        HorizontalPager(pager, Modifier.fillMaxSize(), pageSpacing = 16.dp, userScrollEnabled = !closer, key = { look.items[it].index!! }) { page ->
            val here = look.items[page]
            // null as long as nobody knows, and false if it is none
            val picture by produceState<Pair<ImageBitmap?, Boolean>>(Pictures.known(look.archive, here) to false, here) { value = Pictures.large(look.archive, here) to true }
            val (bitmap, isDone) = picture
            when {
                bitmap != null -> Closer(bitmap, here.name, page == pager.currentPage, { closer = it }) { words = !words }
                isDone -> Text(stringResource(R.string.cannot_show), Modifier.align(Alignment.Center).padding(40.dp), Color.White, textAlign = TextAlign.Center)
                else -> CircularProgressIndicator(Modifier.align(Alignment.Center), Color.White)
            }
        }
        val veil = Color.Black.copy(alpha = 0.55f)
        AnimatedVisibility(words, Modifier.align(Alignment.TopCenter), fadeIn(), fadeOut()) {
            Row(Modifier.fillMaxWidth().background(veil).safeDrawingPadding().padding(start = 4.dp, end = 20.dp, top = 4.dp, bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                IconButton({ furl.back() }) { Icon(Icons.Back, stringResource(R.string.back), tint = Color.White) }
                Column(Modifier.weight(1f).padding(start = 6.dp)) {
                    Text(item.name, color = Color.White, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.MiddleEllipsis)
                    Text("${count(pager.currentPage + 1)} / ${count(look.items.size)} · ${size(item.size)}", color = Color.White.copy(alpha = 0.75f), fontSize = 13.sp)
                }
            }
        }
        AnimatedVisibility(words, Modifier.align(Alignment.BottomCenter), fadeIn(), fadeOut()) {
            Row(Modifier.fillMaxWidth().background(veil).safeDrawingPadding().padding(horizontal = 16.dp, vertical = 10.dp), Arrangement.spacedBy(10.dp)) {
                SideButton(stringResource(R.string.other_app), Icons.Share, Modifier.weight(1f)) { furl.lookAt(look.archive, item) }
                MainButton(stringResource(R.string.unfurl), Icons.Unfurl, Modifier.weight(1f)) { mayWrite { furl.unfurl(look.archive, listOf(item)) } }
            }
        }
    }
}

/** Two fingers or two taps bring it closer; then one finger moves it about. */
@Composable
private fun Closer(picture: ImageBitmap, name: String, isHere: Boolean, closer: (Boolean) -> Unit, tapped: () -> Unit) {
    val scope = rememberCoroutineScope()
    val zoom = remember { Animatable(1f) }
    val at = remember { Animatable(Offset.Zero, Offset.VectorConverter) }
    var room by remember { mutableStateOf(IntSize.Zero) }
    var most by remember { mutableFloatStateOf(4f) }
    /** Its edges stay outside of the screen for as long as it is larger. */
    fun held(to: Offset, by: Float): Offset {
        val fit = min(room.width.toFloat() / picture.width, room.height.toFloat() / picture.height)
        val x = max(picture.width * fit * by - room.width, 0f) / 2
        val y = max(picture.height * fit * by - room.height, 0f) / 2
        return Offset(to.x.coerceIn(-x, x), to.y.coerceIn(-y, y))
    }
    LaunchedEffect(isHere) { if (!isHere) { zoom.snapTo(1f); at.snapTo(Offset.Zero) } }
    LaunchedEffect(isHere, zoom.value > 1.01f) { if (isHere) closer(zoom.value > 1.01f) }
    LaunchedEffect(picture, room) {
        // up to twice as large as its own dots
        if (room.width > 0) most = max(2f * max(picture.width.toFloat() / room.width, picture.height.toFloat() / room.height), 4f)
    }
    Image(
        picture, name,
        Modifier.fillMaxSize().pointerInput(picture) {
            room = size
            detectTapGestures(onTap = { tapped() }, onDoubleTap = { finger ->
                val to = if (zoom.value > 1.01f) 1f else 2.5f
                val place = if (to == 1f) Offset.Zero else held((size.toSize().run { Offset(width / 2, height / 2) } - finger) * (to - 1), to)
                scope.launch { zoom.animateTo(to) }
                scope.launch { at.animateTo(place) }
            })
        }.pointerInput(picture) {
            awaitEachGesture {
                awaitFirstDown(requireUnconsumed = false)
                while (true) {
                    val event = awaitPointerEvent()
                    if (event.changes.none { it.pressed }) break
                    // one finger turns the page
                    if (event.changes.count { it.pressed } < 2 && zoom.value <= 1.01f) continue
                    val by = (zoom.value * event.calculateZoom()).coerceIn(1f, most)
                    val centre = event.calculateCentroid(useCurrent = false)
                    val middle = Offset(size.width / 2f, size.height / 2f)
                    val grip = if (centre == Offset.Unspecified) Offset.Zero else centre - middle
                    val place = held((at.value - grip) * (by / zoom.value) + grip + event.calculatePan(), by)
                    scope.launch { zoom.snapTo(by); at.snapTo(place) }
                    event.changes.forEach { if (it.positionChanged()) it.consume() }
                }
            }
        }.graphicsLayer {
            scaleX = zoom.value
            scaleY = zoom.value
            translationX = at.value.x
            translationY = at.value.y
        },
        contentScale = ContentScale.Fit,
    )
}

/** What stands before a name in a list. */
@Composable
fun Small(archive: Archive, item: Item) {
    val edge = 40.dp
    val dots = with(androidx.compose.ui.platform.LocalDensity.current) { edge.roundToPx() }
    val picture by produceState(if (item.isShown) Pictures.known(archive, item) else null, archive, item) { value = if (item.isShown) Pictures.small(archive, item, dots) else null }
    picture?.let { Image(it, null, Modifier.size(edge).clip(RoundedCornerShape(6.dp)), contentScale = ContentScale.Crop) }
        ?: Icon(Icons.of(item.kind), null, Modifier.size(24.dp), LocalColors.current.let { c -> item.kind?.let { c.kinds[it.ordinal] } ?: c.text2 })
}
