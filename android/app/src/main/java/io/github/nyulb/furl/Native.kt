package io.github.nyulb.furl

import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder

/** What the engine says when something does not work. `code` is one of `Errc`, in the order of `api.rs`. */
class FurlException(val code: Int, message: String) : Exception(message) {
    companion object {
        const val CANCELLED = 0
        const val DISK_FULL = 4
        const val NOT_AN_ARCHIVE = 6
        const val PASSWORD_REQUIRED = 9
        const val WRONG_PASSWORD = 10
        const val UNSUPPORTED = 13
    }
}

/** The other side is `crates/furl-android/src/lib.rs`. */
object Native {
    init {
        System.loadLibrary("furl_android")
    }

    @JvmStatic private external fun call(what: Int, given: ByteArray): ByteArray

    private class Request {
        val bytes = ByteArrayOutputStream()
        fun byte(x: Int) = apply { bytes.write(x) }
        fun int(x: Int) = apply { repeat(4) { bytes.write(x ushr (8 * it)) } }
        fun long(x: Long) = apply { repeat(8) { bytes.write((x ushr (8 * it)).toInt()) } }
        fun text(x: String) = apply { x.toByteArray().let { int(it.size); bytes.write(it) } }
    }

    private fun ask(what: Int, given: Request.() -> Unit = {}): ByteBuffer {
        val answer = ByteBuffer.wrap(call(what, Request().apply(given).bytes.toByteArray())).order(ByteOrder.LITTLE_ENDIAN)
        if (answer.get().toInt() != 0) throw FurlException(answer.int, answer.text())
        return answer
    }
    private fun ByteBuffer.text(): String {
        val n = int
        val s = String(array(), position(), n, Charsets.UTF_8)
        position(position() + n)
        return s
    }

    fun version() = ask(0).text()

    /** One of the states that an archive keeps. `added` is what it takes there. */
    class Version(val number: Int, val created: Long, val files: Int, val bytes: Long, val added: Long)
    class Opened(
        val handle: Long, val files: Int, val folders: Int, val unpacked: Long, val packed: Long, val encrypted: Boolean,
        val damaged: Boolean, val created: Long, val comment: String, val flaw: String,
        /** The one that all of this is about, and all that there are, the oldest first. Most archives keep none. */
        val version: Int, val versions: List<Version>,
    )
    /** Version 0 is what the archive has now. */
    fun open(job: Long, path: String, name: String, password: String, version: Int) =
        ask(1) { long(job).text(path).text(name).text(password).int(version) }.run {
            Opened(long, int, int, long, long, get() != 0.toByte(), get() != 0.toByte(), long, text(), text(), int, List(int) { Version(int, millis(long), int, long, long) })
        }

    fun entries(archive: Long): List<Entry> = ask(2) { long(archive) }.run {
        List(int) { i -> Entry(i, text(), get().toInt().let { if (it < 0) null else Kind.entries[it] }, long, long, long.let { if (it == 0L) 0 else millis(it) }) }
    }
    fun close(archive: Long) { ask(3) { long(archive) } }

    /** 0 threads are as many as there are processors. `prove`: what is packed is unpacked once more before it counts. */
    fun newJob(threads: Int = 0, prove: Boolean = false) = ask(4) { int(threads).byte(if (prove) 1 else 0) }.long
    class Progress(val phase: Int, val total: Long, val done: Long, val filesTotal: Int, val filesDone: Int, val seconds: Double, val current: String) {
        fun part() = if (total > 0) (done.toDouble() / total).toFloat().coerceIn(0f, 1f) else 0f
        fun percent() = (part() * 100).toInt()
        /** At first the engine only looks at the files, and none of them is done. */
        val hasBegun get() = done > 0 && total > 0
        val isFinishing get() = phase == 4
    }
    fun progress(job: Long) = ask(5) { long(job) }.run { Progress(get().toInt(), long, long, int, int, double, text()) }
    fun stop(job: Long) { ask(6) { long(job) } }
    fun pause(job: Long) { ask(7) { long(job) } }
    fun resume(job: Long) { ask(8) { long(job) } }
    fun endJob(job: Long) { ask(9) { long(job) } }

    /** `diskFails` and `memoryFails`: people have to hear of that, even if all went well. */
    class Stats(val files: Int, val folders: Int, val bytes: Long, val seconds: Double, val diskFails: Boolean, val memoryFails: Boolean, val skippedCount: Int, val skipped: List<Pair<String, String>>)
    private fun ByteBuffer.stats() = Stats(int, int, long, double, get() != 0.toByte(), get() != 0.toByte(), int, List(int) { text() to text() })
    fun extract(archive: Long, job: Long, to: String, withoutPrefix: String, which: List<Int>) =
        ask(10) { long(archive).long(job).text(to).text(withoutPrefix).int(which.size); which.forEach { int(it) } }.stats()
    fun kinds(names: List<String>) = ask(12) { int(names.size); names.forEach { text(it) } }.let { a -> names.map { Kind.entries[a.get().toInt()] } }

    class Created(val stats: Stats, val packed: Long, val path: String)
    // the system on the PC counts in tenths of a microsecond since 1601
    private const val SINCE_1601 = 116_444_736_000_000_000
    private fun millis(time: Long) = (time - SINCE_1601) / 10_000
    private fun Request.lend(files: List<Picked>) = apply {
        int(files.size)
        files.forEach { text(it.path).byte(if (it.kind == null) 1 else 0).long(it.size).long(it.modified * 10_000 + SINCE_1601) }
    }
    /** Meanwhile others have to `bring` what is `wanted`. An archive that keeps versions must not be there yet. */
    fun create(job: Long, level: Int, password: String, target: String, versions: Boolean, files: List<Picked>) = ask(13) {
        long(job).byte(level).text(password).text(target).byte(if (versions) 1 else 0).lend(files)
    }.run { Created(stats(), long, text()) }
    /** Waits. A ticket and the number of a file; null when there is nothing more to come. */
    fun wanted(job: Long) = ask(14) { long(job) }.run { long to int }.takeIf { it.first != 0L }
    /** `file` is a descriptor that belongs to the engine from here on, or -1. */
    fun bring(job: Long, ticket: Long, file: Int) { ask(15) { long(job).long(ticket).int(file) } }
    /** Closes the archive first, whatever comes of it. The same goes for `create` about what is `wanted`. `remove` has paths, those of folders with '/' at the end. */
    fun change(job: Long, archive: Long, path: String, password: String, add: List<Picked>, remove: List<String>) =
        ask(16) { long(job).long(archive).text(path).text(password).lend(add).int(remove.size); remove.forEach { text(it) } }.stats()
    /** Takes versions out. */
    fun forget(job: Long, archive: Long, path: String, password: String, versions: List<Int>) =
        ask(17) { long(job).long(archive).text(path).text(password).int(versions.size); versions.forEach { int(it) } }.stats()
    /** All of a file, or its beginning. */
    fun read(archive: Long, entry: Int, limit: Long): ByteBuffer = ask(18) { long(archive).int(entry).long(limit) }
    fun test(archive: Long, job: Long) = ask(11) { long(archive).long(job) }.stats()
}
