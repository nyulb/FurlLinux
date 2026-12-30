package io.github.nyulb.furl

import java.io.File

/** The order is that of `base/kinds.rs`. */
enum class Kind(val words: Int) {
    Text(R.string.kind_text), Code(R.string.kind_code), Program(R.string.kind_program), Picture(R.string.kind_picture), Media(R.string.kind_media), Other(R.string.kind_other)
}

/** `kind` is null for a folder, and `modified` 0 if the archive does not say. Paths have '/' between their parts and none at the end. */
class Entry(val index: Int, val path: String, val kind: Kind?, val size: Long, val packed: Long, val modified: Long)

/** What one screen shows of a folder. A folder that the archive does not list is as old as the latest file in it. `index` is that of the entry, or null for a folder that the archive does not list by itself. */
class Item(val name: String, val path: String, val index: Int?, val kind: Kind?, val size: Long, val files: Int, val modified: Long) {
    val isFolder get() = kind == null
}

class Stripe(val kind: Kind, val share: Float)

/** `path` is where it is on the disk, if we have found out. */
class Archive(val source: String, val name: String, val about: Native.Opened, val entries: List<Entry>, val password: String, val path: File?, private val whenClosed: () -> Unit) {
    /** Only the latest version can be changed. */
    val isLatest get() = about.versions.isEmpty() || about.versions.last().number == about.version
    val stripes: List<Stripe> = stripesOf(entries.mapNotNull { e -> e.kind?.let { it to e.size } })
    /** Bytes by kind, each of all of them. */
    val shares: List<Stripe> = LongArray(Kind.entries.size).let { sums ->
        entries.forEach { e -> e.kind?.let { sums[it.ordinal] += e.size + 1 } }
        val all = sums.sum().toFloat()
        Kind.entries.filter { sums[it.ordinal] > 0 }.map { Stripe(it, sums[it.ordinal] / all) }
    }
    val title get() = name.removeSuffix(".furl").removeSuffix(".FURL").ifEmpty { name }
    private var closed = false

    @Synchronized fun close() {
        if (closed) return
        closed = true
        Native.close(about.handle)
        whenClosed()
    }
    /** Before it is changed: what the system has given us for it holds on to the file as well. The engine closes its own side when it begins. */
    @Synchronized fun letGo() {
        closed = true
        whenClosed()
    }
    fun hasFolder(path: String) = path.isEmpty() || entries.any { it.path.startsWith(path) && (it.path.getOrNull(path.length) == '/' || (it.path.length == path.length && it.kind == null)) }

    private class Sum(var index: Int? = null, var own: Long = 0, var latest: Long = 0, var size: Long = 0, var files: Int = 0) {
        fun add(e: Entry) {
            latest = maxOf(latest, e.modified)
            if (e.kind != null) { size += e.size; files += 1 }
        }
        fun isListed(e: Entry) { index = e.index; own = e.modified }
        fun item(name: String, path: String) = Item(name, path, index, null, size, files, if (index != null) own else latest)
    }
    /** What lies in this folder. `folder` is empty for the top. */
    fun itemsIn(folder: String): List<Item> {
        val prefix = if (folder.isEmpty()) "" else "$folder/"
        val folders = HashMap<String, Sum>()
        val files = ArrayList<Item>()
        for (e in entries) {
            if (!e.path.startsWith(prefix) || e.path.length == prefix.length) continue
            val slash = e.path.indexOf('/', prefix.length)
            when {
                slash >= 0 -> folders.getOrPut(e.path.substring(prefix.length, slash), ::Sum).add(e)
                e.kind == null -> folders.getOrPut(e.path.substring(prefix.length), ::Sum).isListed(e)
                else -> files += Item(e.path.substring(prefix.length), e.path, e.index, e.kind, e.size, 1, e.modified)
            }
        }
        return folders.map { (name, s) -> s.item(name, prefix + name) } + files
    }
    /** All files and folders of the archive. */
    private val everything: List<Item> by lazy {
        val folders = HashMap<String, Sum>()
        val files = ArrayList<Item>()
        for (e in entries) {
            if (e.kind == null) folders.getOrPut(e.path, ::Sum).isListed(e)
            else files += Item(e.path.substringAfterLast('/'), e.path, e.index, e.kind, e.size, 1, e.modified)
            var slash = e.path.lastIndexOf('/')
            while (slash > 0) {
                folders.getOrPut(e.path.substring(0, slash), ::Sum).add(e)
                slash = e.path.lastIndexOf('/', slash - 1)
            }
        }
        folders.map { (path, s) -> s.item(path.substringAfterLast('/'), path) } + files
    }
    /** Takes a moment in a large archive. */
    fun found(query: Query) = everything.filter { query.matches(it.path, it.path.length - it.name.length) }

    /** The entries that stand for these items. */
    fun entriesOf(items: Collection<Item>): List<Int> {
        val single = items.mapNotNull { it.index }
        val unlisted = items.filter { it.index == null }.map { it.path + "/" }
        // what has been found may be a folder and something in it as well
        return if (unlisted.isEmpty()) single.distinct() else (single + entries.filter { e -> unlisted.any(e.path::startsWith) }.map { it.index }).distinct()
    }
}

// ---- the pattern of a roll, as `archive_model.rs` makes it: contents in their order, boiled down to a few stretches in true proportion

private class Run(var kind: Kind, var weight: Double)

fun stripesOf(files: List<Pair<Kind, Long>>): List<Stripe> {
    var runs = ArrayList<Run>()
    val truth = DoubleArray(Kind.entries.size)
    for ((kind, size) in files) {
        // even an empty file is something
        val weight = size + 1.0
        truth[kind.ordinal] += weight
        val last = runs.lastOrNull()
        if (last?.kind == kind) last.weight += weight else runs += Run(kind, weight)
        if (runs.size >= 4096) runs = squeezed(runs)
    }
    val sum = truth.sum()
    if (sum <= 0) return emptyList()
    runs.forEach { it.weight /= sum }
    reduce(runs, 16, 0.025)
    // Joining runs shifted a little from one kind to another; stretch each kind back to its true share.
    val now = DoubleArray(truth.size)
    runs.forEach { now[it.kind.ordinal] += it.weight }
    runs.forEach { it.weight *= truth[it.kind.ordinal] / sum / now[it.kind.ordinal] }
    val total = runs.sumOf { it.weight }
    return runs.map { Stripe(it.kind, (it.weight / total).toFloat()) }
}
private fun squeezed(runs: List<Run>): ArrayList<Run> {
    val half = ArrayList<Run>()
    for (pair in runs.chunked(2)) {
        val run = Run(pair.maxBy { it.weight }.kind, pair.sumOf { it.weight })
        val last = half.lastOrNull()
        if (last?.kind == run.kind) last.weight += run.weight else half += run
    }
    return half
}
/** Gives the smallest ones to a neighbour until few enough are left and none of them is tiny. */
private fun reduce(runs: MutableList<Run>, most: Int, least: Double) {
    while (runs.size > 1) {
        val i = runs.indices.minBy { runs[it].weight }
        if (runs.size <= most && runs[i].weight >= least) break
        val into = when {
            i == 0 -> 1
            i + 1 == runs.size || runs[i - 1].weight >= runs[i + 1].weight -> i - 1
            else -> i + 1
        }
        runs[into].weight += runs[i].weight
        runs.removeAt(i)
        for (k in runs.size - 1 downTo 1) if (runs[k].kind == runs[k - 1].kind) {
            runs[k - 1].weight += runs[k].weight
            runs.removeAt(k)
        }
    }
}
fun simplify(stripes: List<Stripe>, most: Int): List<Stripe> {
    val runs = stripes.mapTo(ArrayList()) { Run(it.kind, it.share.toDouble()) }
    reduce(runs, most, 0.05)
    return runs.map { Stripe(it.kind, it.weight.toFloat()) }
}
