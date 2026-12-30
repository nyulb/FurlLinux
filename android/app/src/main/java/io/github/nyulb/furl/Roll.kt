package io.github.nyulb.furl

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import kotlin.math.PI
import kotlin.math.atan2
import kotlin.math.ceil
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin
import kotlin.math.sqrt

// The roll of the app for the PC, `gfx/roll.rs`: a ribbon wound into a spiral, seen from the end, with a flat tail. The same geometry, so that both
// look alike. All of it is in dp; `inDp` scales the canvas.

private const val PI_F = PI.toFloat()
/** Part of the thickness that lies in the ribbon's own shade. */
private const val UNDERSIDE = 0.24f

/** A stretch of ribbon in one colour. Shares add up to 1, from the core outwards to the tail. */
class Band(val color: Color, val share: Float)

fun FurlColors.bandsOf(stripes: List<Stripe>) =
    if (stripes.isEmpty()) listOf(Band(surface3, 1f)) else stripes.map { Band(ribbons[it.kind.ordinal], it.share) }
fun FurlColors.brandBands() = listOf(Band(rollCream, 0.20f), Band(rollCoral, 0.80f))

fun DrawScope.inDp(draw: DrawScope.() -> Unit) = density.let { d -> withTransform({ scale(d, d, Offset.Zero) }, draw) }

private class Piece(val curve: Path, val color: Color, val first: Offset?, val last: Offset?)

private fun Path.hermite(p0: Offset, t0: Offset, p1: Offset, t1: Offset) =
    cubicTo(p0.x + t0.x / 3, p0.y + t0.y / 3, p1.x - t1.x / 3, p1.y - t1.y / 3, p1.x, p1.y)

/** The ribbon in its shade, then the lit face a little thinner and higher, so the shade shows along the lower edge everywhere. */
private fun DrawScope.paint(pieces: List<Piece>, thickness: Float, shadeOf: (Color) -> Color) {
    fun lay(p: Piece, color: Color, width: Float, up: Float) = withTransform({ translate(0f, -up) }) {
        drawPath(p.curve, color, style = Stroke(width))
        // round where the ribbon begins and ends
        p.first?.let { drawCircle(color, width / 2, it) }
        p.last?.let { drawCircle(color, width / 2, it) }
    }
    val shade = thickness * UNDERSIDE
    pieces.forEach { lay(it, shadeOf(it.color), thickness, 0f) }
    pieces.forEach { lay(it, it.color, thickness - shade, shade / 2) }
}
private inline fun eachBand(bands: List<Band>, total: Float, high: Float, draw: (Float, Float, Color, Boolean, Boolean) -> Unit) {
    var at = 0f
    bands.forEachIndexed { i, band ->
        val from = at
        val last = i + 1 == bands.size
        at = if (last) total else at + band.share * total
        val a = max(from, 0f)
        val b = min(at, high)
        if (b > a) draw(a, b, band.color, i == 0, last)
    }
}
private inline fun walk(from: Float, to: Float, longest: Float, stepTo: (Float, Float) -> Unit) {
    val steps = max(ceil((to - from) / longest).toInt(), 1)
    val step = (to - from) / steps
    repeat(steps) { stepTo(from + step * it, step) }
}

class Roll private constructor(private val pitch: Float, val thickness: Float, private val core: Float, private val length: Float, val rest: Float, val start: Float) {
    private fun theta(u: Float) = (sqrt(core * core + max(u, 0f) * pitch / PI_F) - core) * 2 * PI_F / pitch
    fun radiusAt(wound: Float) = sqrt(core * core + max(wound, 0f) * pitch / PI_F) + thickness / 2
    private val growth get() = pitch / (2 * PI_F)
    /** How far to the right of its centre a roll lets go of the ribbon. */
    private fun lift(wound: Float): Float {
        val outer = core + growth * theta(wound)
        return outer * cos(atan2(outer, growth))
    }

    /** Wound up to `wound`, flat after that. `xAt(s)` says where a flat point lies, `yAt(x, s)` how high. */
    private fun DrawScope.weave(
        wound: Float, visible: Float, thickness: Float, bands: List<Band>, shadeOf: (Color) -> Color, xAt: (Float) -> Float, yAt: (Float, Float) -> Float,
    ) {
        val k = growth
        val end = theta(wound)
        val outer = core + k * end
        // The ribbon leaves the spiral where its tangent is level, a hair to the right of the lowest point.
        val contact = atan2(outer, k)
        val lift = xAt(wound)
        val centre = Offset(lift - outer * cos(contact), yAt(lift, wound) - outer * sin(contact))
        fun at(th: Float): Offset {
            val r = core + k * th
            val phi = contact + (end - th)
            return Offset(centre.x + r * cos(phi), centre.y + r * sin(phi))
        }
        fun tangent(th: Float, step: Float): Offset {
            val r = core + k * th
            val phi = contact + (end - th)
            return Offset((k * cos(phi) + r * sin(phi)) * step, (k * sin(phi) - r * cos(phi)) * step)
        }
        fun flat(s: Float) = xAt(s).let { Offset(it, yAt(it, s)) }
        fun slope(s: Float, step: Float) = (flat(s + 0.5f) - flat(s - 0.5f)) * step

        val pieces = ArrayList<Piece>(bands.size)
        eachBand(bands, length, visible) { a, to, color, first, last ->
            // Every stretch runs on a little under the next one, so no background shines through the joint.
            val b = if (last) to else min(to + 0.7f, visible)
            val curve = Path()
            val from = if (a < wound) at(theta(a)) else flat(a)
            curve.moveTo(from.x, from.y)
            if (a < wound) walk(theta(a), theta(min(b, wound)), PI_F / 5) { t, step ->
                curve.hermite(at(t), tangent(t, step), at(t + step), tangent(t + step, step))
            }
            if (b > wound) walk(max(a, wound), b, 24f) { s, step ->
                curve.hermite(flat(s), slope(s, step), flat(s + step), slope(s + step, step))
            }
            pieces += Piece(curve, color, from.takeIf { first }, (if (b > wound) flat(b) else at(theta(b))).takeIf { last && b >= length })
        }
        paint(pieces, thickness, shadeOf)
    }

    /** The flat ribbon lies with its centre line at `ground.y`; the roll sits on it, centred on `ground.x`. `right` is where the visible area ends. */
    fun draw(scope: DrawScope, ground: Offset, woundUp: Float, bands: List<Band>, shadeOf: (Color) -> Color, right: Float, ripple: Float) {
        val wound = woundUp.coerceIn(0f, length)
        val lift = ground.x + lift(wound)
        val visible = min(length, wound + max(right - lift, 0f) + thickness)
        scope.weave(wound, visible, thickness, bands, shadeOf, { s -> lift + s - wound }) { x, s ->
            if (ripple > 0) ground.y + ripple * waveAt(s, x - lift, length - wound) else ground.y
        }
    }

    /** The end of an extraction: from what `draw` shows (t = 0) to all of the ribbon lying flat, `width` wide around `ground.x` on the line `level` (t = 1). */
    fun drawUnfurl(
        scope: DrawScope, t: Float, woundUp: Float, ground: Offset, width: Float, level: Float, bands: List<Band>, shadeOf: (Color) -> Color,
        right: Float, ripple: Float, swing: Float, phase: Float,
    ) {
        val lift = ground.x + lift(woundUp)
        val left = ground.x - width / 2
        val wound = woundUp * (1 - t)
        val xAt = { s: Float -> (lift + s - wound).let { it + (left + width * s / length - it) * t } }
        val per = (xAt(length) - xAt(wound)) / (length - wound)
        val visible = min(length, wound + (max(right - xAt(wound), 0f) + thickness) / per)
        val high = ground.y + (level - ground.y) * t
        scope.weave(wound, visible, thickness + 3 * t, bands, shadeOf, xAt) { x, s ->
            val along = 2 * PI_F * (x - left) / width
            // A wave runs out to the free end, where it is highest.
            val free = s / length
            high + ripple * waveAt(s, x - xAt(wound), length - wound) * (1 - t) + 6 * t * sin(along * 1.1f + 0.7f) +
                swing * t * free * sin(along * 0.9f - phase)
        }
    }

    /** The finished roll in a square of this size, the way the eye sees it in the middle. `turn` unwinds it by that length. */
    fun drawStill(scope: DrawScope, size: Float, bands: List<Band>, shadeOf: (Color) -> Color, turn: Float = 0f) {
        val over = max(length - rest - radiusAt(rest), 0f)
        val ground = Offset(size / 2 - over / 2, size / 2 + radiusAt(rest) - thickness / 2)
        draw(scope, ground, rest - turn, bands, shadeOf, 1e6f, 0f)
    }

    companion object {
        /** `outer` is the outside radius when wound up. `tail` is the flat part that stays out at rest, in outside radii. */
        fun with(outer: Float, turns: Float, core: Float = 1.1f, gap: Float = 0.19f, tail: Float = 1.35f): Roll {
            val pitch = outer / (core + turns + (1 - gap) / 2)
            val inner = core * pitch
            val full = 2 * PI_F * turns
            val rest = inner * full + pitch * full * full / (4 * PI_F)
            return Roll(pitch, pitch * (1 - gap), inner, rest + tail * outer, rest, inner * 2 * PI_F * 0.9f)
        }
        /** One that suits a small square. Few, thick turns when small. */
        fun fitted(size: Float) = when {
            size < 34 -> with(size / 2, 2.6f, 0.95f, 0.24f)
            size < 80 -> with(size / 2, 4f)
            else -> with(size / 2, 6.5f)
        }
    }
}
/** Waves that sit in the ribbon and travel with it. The roll pulls it straight where it takes it up, and what is left at the end lies flat. */
private fun waveAt(s: Float, distance: Float, flatLength: Float): Float {
    val t = (distance / 220).coerceIn(0f, 1f)
    val rest = ((flatLength - 260) / 500).coerceIn(0f, 1f)
    return t * t * (3 - 2 * t) * rest * sin(s * (2 * PI_F / 330))
}

/** A flat ribbon from `x0` to `x1` whose centre line is around `y`. */
fun DrawScope.drawRibbon(x0: Float, x1: Float, y: Float, thickness: Float, amplitude: Float, length: Float, phase: Float, bands: List<Band>, shadeOf: (Color) -> Color) {
    val k = 2 * PI_F / length
    val width = x1 - x0
    fun height(x: Float) = y + amplitude * sin(k * x + phase) + amplitude * 0.35f * sin(k * 0.43f * x + phase * 0.6f + 1.3f)
    fun slope(x: Float) = height(x + 0.5f) - height(x - 0.5f)
    val pieces = ArrayList<Piece>(bands.size)
    eachBand(bands, width, width) { a, to, color, first, last ->
        val b = if (last) to else min(to + 0.7f, width)
        val curve = Path().apply { moveTo(x0 + a, height(x0 + a)) }
        walk(x0 + a, x0 + b, 36f) { x, step ->
            curve.hermite(Offset(x, height(x)), Offset(step, slope(x) * step), Offset(x + step, height(x + step)), Offset(step, slope(x + step) * step))
        }
        pieces += Piece(curve, color, Offset(x0, height(x0)).takeIf { first }, Offset(x1, height(x1)).takeIf { last })
    }
    paint(pieces, thickness, shadeOf)
}

/** A value on a spring, as `ui/anim.rs` has it: the exact solution, not steps of an approximation. */
class Spring(var value: Float = 0f) {
    var target = value
    var speed = 0f
    fun step(dt: Float, rate: Float, damping: Float) {
        val x = value - target
        val fall = exp(-damping * rate * dt)
        if (damping >= 1) {
            val b = speed + rate * x
            value = target + (x + b * dt) * fall
            speed = (speed - rate * b * dt) * fall
        } else {
            val turn = rate * sqrt(1 - damping * damping)
            val b = (speed + damping * rate * x) / turn
            val s = sin(turn * dt)
            val c = cos(turn * dt)
            value = target + (x * c + b * s) * fall
            speed = ((b * turn - damping * rate * x) * c - (x * turn + damping * rate * b) * s) * fall
        }
    }
}
