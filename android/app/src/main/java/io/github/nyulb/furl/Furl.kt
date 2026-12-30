package io.github.nyulb.furl

import android.app.Application
import android.content.Intent
import android.media.MediaScannerConnection
import android.net.Uri
import android.os.Environment
import android.os.ParcelFileDescriptor
import android.provider.OpenableColumns
import android.system.Os
import android.system.OsConstants
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import kotlin.concurrent.thread

class FurlApplication : Application() {
    val furl by lazy { Furl(this) }
}

class Recent(val source: String, val name: String, val smaller: Int, val packed: Long, val at: Long, val stripes: List<Stripe>)

sealed interface Screen {
    object Home : Screen
    class Opening(val name: String, val job: Long) : Screen
    class Browse(val archive: Archive) : Screen
    class Create(val draft: Draft) : Screen
    class Work(val job: Job) : Screen
    object Settings : Screen
    object About : Screen
    class Reading(val notice: Notice) : Screen
}
/** By how many percent. */
fun smaller(unpacked: Long, packed: Long) = if (unpacked > 0) (100 - packed * 100 / unpacked).toInt() else 0

enum class JobState { Running, Finished, Cancelled, Failed }
enum class JobKind(val doing: Int, val doneIn: Int) {
    Extract(R.string.unfurling, R.string.unfurled_in), Test(R.string.testing, R.string.everything_in_order), Create(R.string.furling, R.string.furled_in)
}
/** Something that takes a while. It has either an archive that is there already, or the draft of a new one. `folder` is where it all goes, below Download. */
class Job(val kind: JobKind, val archive: Archive?, val draft: Draft?, val what: String, val folder: String, threads: Int) {
    val stripes = archive?.stripes ?: draft!!.stripes
    /** The new archive. */
    var made: File? by mutableStateOf(null)
    var packed by mutableLongStateOf(0L)
    val number = Native.newJob(threads)
    var state by mutableStateOf(JobState.Running)
    var paused by mutableStateOf(false)
    var stats: Native.Stats? by mutableStateOf(null)
    var error by mutableStateOf("")
    /** Whether a job that came to no good end has left something in its folder. */
    var leftovers by mutableStateOf(false)
    fun cancel() = Native.stop(number)
    fun pause(on: Boolean) {
        paused = on
        if (on) Native.pause(number) else Native.resume(number)
    }
}
class Question(val source: String, val name: String, val wrong: Boolean)

/** The state of the app. It outlives the window, so that nothing ends when somebody turns the phone. */
class Furl(private val app: Application) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    var screen: Screen by mutableStateOf(Screen.Home)
        private set
    var password: Question? by mutableStateOf(null)
        private set
    /** Something to tell in a sentence. */
    var message: String? by mutableStateOf(null)
    /** Where somebody is in the archive, and what is chosen there. */
    var folder by mutableStateOf("")
        private set
    val chosen = mutableStateListOf<String>()
    /** What somebody looks for in the archive, if they do. */
    var search: TextFieldState? by mutableStateOf(null)
        private set
    val settings = Settings(app)
    val job get() = (screen as? Screen.Work)?.job
    /** Whether anybody sees the app. */
    var visible = false
    val recent = mutableStateListOf<Recent>()
    /** A file that was unpacked to be looked at. */
    var lookAt: File? by mutableStateOf(null)

    private val list = File(app.filesDir, "recent.json")
    init {
        runCatching { read(list.readText()) }
        scope.launch(Dispatchers.IO) { clearAway() }
    }

    private fun text(id: Int, vararg values: Any) = app.getString(id, *values)
    private fun wordsFor(e: Throwable, name: String) = when ((e as? FurlException)?.code) {
        FurlException.NOT_AN_ARCHIVE, FurlException.UNSUPPORTED -> if ("libarchive" in e.message.orEmpty() || e.code == FurlException.NOT_AN_ARCHIVE) text(R.string.only_furl, name) else e.message!!
        FurlException.WRONG_PASSWORD -> text(R.string.wrong_password)
        FurlException.DISK_FULL -> text(R.string.no_space)
        null -> text(R.string.cannot_open)
        else -> e.message!!
    }

    // ---- opening

    private class Source(val path: String, val close: () -> Unit)
    /** The engine jumps about in an archive. What a cloud or another app only sends from front to back is copied first. */
    private fun sourceOf(uri: Uri): Source {
        val file: ParcelFileDescriptor = app.contentResolver.openFileDescriptor(uri, "r") ?: throw java.io.FileNotFoundException()
        if (OsConstants.S_ISREG(Os.fstat(file.fileDescriptor).st_mode)) return Source("/proc/self/fd/${file.fd}") { file.close() }
        val copy = File.createTempFile("archive", ".furl", app.cacheDir)
        ParcelFileDescriptor.AutoCloseInputStream(file).use { from -> copy.outputStream().use { from.copyTo(it) } }
        return Source(copy.path) { copy.delete() }
    }
    private fun nameOf(uri: Uri): String = runCatching {
        app.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { if (it.moveToFirst()) it.getString(0) else null }
    }.getOrNull() ?: uri.lastPathSegment?.substringAfterLast('/') ?: "archive.furl"

    /** From another app: files that are shared, or one that was tapped. */
    fun receive(files: List<Uri>, toOpen: Boolean) {
        if (files.isEmpty()) { message = text(R.string.nothing_shared); return }
        scope.launch {
            val one = files.singleOrNull()
            val open = one != null && (toOpen || withContext(Dispatchers.IO) { nameOf(one) }.endsWith(".furl", true))
            job?.let { if (it.state == JobState.Running) { message = text(R.string.busy); return@launch } else leaveJob(it) }
            if (open) return@launch open(one)
            password = null
            val draft = (screen as? Screen.Create)?.draft ?: Draft(settings.level).also { leaveArchive(); screen = Screen.Create(it) }
            addFiles(draft, files)
        }
    }
    fun open(uri: Uri) {
        // so that it can be opened from the list tomorrow
        runCatching { app.contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION) }
        open(uri.toString(), null, "")
    }
    fun open(source: String, knownName: String?, with: String) {
        password = null
        val job = Native.newJob()
        val opening = Screen.Opening(knownName ?: "", job)
        if (screen is Screen.Work) return Native.endJob(job)
        leaveArchive()
        screen = opening
        scope.launch {
            var name = knownName ?: ""
            val result = withContext(Dispatchers.IO) {
                runCatching {
                    val uri = Uri.parse(source)
                    if (name.isEmpty()) name = nameOf(uri)
                    val from = sourceOf(uri)
                    try {
                        val about = Native.open(job, from.path, name, with)
                        Archive(source, name, about, Native.entries(about.handle), from.close)
                    } catch (e: Throwable) {
                        from.close()
                        throw e
                    }
                }.also { Native.endJob(job) }
            }
            // somebody may have gone back meanwhile
            if (screen !== opening) return@launch result.fold({ it.close() }, {})
            result.onSuccess {
                folder = ""
                screen = Screen.Browse(it)
                // what another app has lent for now cannot be opened again from a list
                if (lasts(Uri.parse(source))) remember(it)
            }.onFailure { e ->
                screen = Screen.Home
                when ((e as? FurlException)?.code) {
                    FurlException.CANCELLED -> {}
                    FurlException.PASSWORD_REQUIRED -> password = Question(source, name, false)
                    FurlException.WRONG_PASSWORD -> password = Question(source, name, with.isNotEmpty())
                    else -> message = wordsFor(e, name)
                }
            }
        }
    }
    fun forgetQuestion() { password = null }

    // ---- moving about

    fun show(page: Screen) { screen = page }
    fun enter(path: String) { chosen.clear(); search = null; folder = path }
    fun look() { chosen.clear(); search = TextFieldState() }
    fun lookNoMore() { chosen.clear(); search = null }
    fun toggle(item: Item) { if (!chosen.remove(item.path)) chosen += item.path }
    /** False if there is nothing to go back to. */
    fun back(): Boolean {
        when (val s = screen) {
            Screen.Home -> return false
            is Screen.Opening -> { runCatching { Native.stop(s.job) }; screen = Screen.Home }
            is Screen.Browse -> when {
                chosen.isNotEmpty() -> chosen.clear()
                search != null -> search = null
                folder.isNotEmpty() -> folder = folder.substringBeforeLast('/', "")
                else -> { leaveArchive(); screen = Screen.Home }
            }
            is Screen.Create, Screen.Settings -> screen = Screen.Home
            Screen.About -> screen = Screen.Settings
            is Screen.Reading -> screen = Screen.About
            is Screen.Work -> if (s.job.state != JobState.Running) leaveJob(s.job)
        }
        return true
    }
    fun leaveJob(job: Job) {
        Native.endJob(job.number)
        chosen.clear()
        screen = when {
            job.archive != null -> Screen.Browse(job.archive)
            // what has been chosen is still there if it did not work
            job.state == JobState.Finished -> Screen.Home
            else -> Screen.Create(job.draft!!)
        }
    }
    private fun leaveArchive() {
        chosen.clear()
        search = null
        (screen as? Screen.Browse)?.archive?.let { a -> scope.launch(Dispatchers.IO) { a.close() } }
    }

    // ---- working

    private val download get() = @Suppress("DEPRECATION") Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS)

    /** What is left of an archive, or was copied to be read, when the system has ended the app in the middle of it. */
    private fun clearAway() {
        val unfinished = Regex(""".+\.furl\.\d+-\d+-\d+\.tmp""")
        File(download, "Furl").listFiles { f -> f.isFile && unfinished.matches(f.name) }?.forEach { it.delete() }
        app.cacheDir.listFiles { f -> f.isFile && (f.extension == "tmp" || f.extension == "furl") }?.forEach { it.delete() }
        // leave to read what nobody will ask for any more; Android only remembers so many
        val listed = recent.mapTo(HashSet()) { it.source }
        for (p in app.contentResolver.persistedUriPermissions) if (p.uri.toString() !in listed) runCatching { app.contentResolver.releasePersistableUriPermission(p.uri, Intent.FLAG_GRANT_READ_URI_PERMISSION) }
    }

    /** All of the archive if nothing is given. */
    fun unfurl(archive: Archive, items: List<Item>) {
        // Never into a folder that is there already: so nothing is ever replaced.
        val base = File(download, "Furl")
        val name = archive.title
        val within = if (items.isEmpty() || search != null) "" else folder
        val folder = generateSequence(1) { it + 1 }.map { if (it == 1) name else "$name ($it)" }.first { !File(base, it).exists() }
        work(Job(JobKind.Extract, archive, null, archive.name, "Furl/$folder", settings.threads)) { job ->
            val to = File(base, folder)
            if (!to.mkdirs()) throw java.io.IOException(to.path)
            Native.extract(archive.about.handle, job.number, to.path, within, archive.entriesOf(items)).also { seen(to) }
        }
    }
    /** Galleries and the like hear of new files. */
    private fun seen(file: File) = MediaScannerConnection.scanFile(app, arrayOf(file.path), null, null)

    fun newArchive() { screen = Screen.Create(Draft(settings.level)) }
    fun addFiles(draft: Draft, uris: List<Uri>) = add(draft) { app.contentResolver.files(uris) }
    fun addFolder(draft: Draft, tree: Uri) = add(draft) {
        // until the app starts anew, so that its files can be read even when the window is gone
        runCatching { app.contentResolver.takePersistableUriPermission(tree, Intent.FLAG_GRANT_READ_URI_PERMISSION) }
        listOf(app.contentResolver.folder(tree))
    }
    private fun add(draft: Draft, look: () -> List<Chosen>) {
        draft.looking += 1
        scope.launch {
            withContext(Dispatchers.IO) { runCatching(look) }.onSuccess(draft::add).onFailure { message = text(R.string.cannot_read_folder) }
            draft.looking -= 1
        }
    }
    fun create(draft: Draft) {
        val files = draft.items.flatMap { it.all }
        val (level, password) = draft.level to draft.password.text.toString()
        work(Job(JobKind.Create, null, draft, draft.fileName, "Furl", settings.threads)) { job ->
            val base = File(download, "Furl")
            if (!base.isDirectory && !base.mkdirs()) throw java.io.IOException(base.path)
            // The engine asks for files as it gets to them, several at a time.
            repeat(8) {
                thread(name = "furl opener") {
                    runCatching {
                        while (true) {
                            val (ticket, i) = Native.wanted(job.number) ?: break
                            Native.bring(job.number, ticket, app.contentResolver.openForEngine(files[i].uri, app.cacheDir))
                        }
                    }
                }
            }
            val done = Native.create(job.number, level, password, File(base, job.what).path, files)
            val made = File(done.path)
            seen(made)
            withContext(Dispatchers.Main) {
                job.made = made
                job.packed = done.packed
                remember(Uri.fromFile(made).toString(), made.name, done.stats.bytes, done.packed, job.stripes)
            }
            done.stats
        }
    }
    fun test(archive: Archive) = work(Job(JobKind.Test, archive, null, archive.name, "", settings.threads)) { Native.test(archive.about.handle, it.number) }

    private fun work(job: Job, run: suspend (Job) -> Native.Stats) {
        if (screen !is Screen.Browse && screen !is Screen.Create) return Native.endJob(job.number)
        screen = Screen.Work(job)
        WorkService.start(app, job.draft?.items?.map { it.uri }.orEmpty())
        scope.launch {
            withContext(Dispatchers.IO) {
                runCatching { run(job) }.onFailure { if (job.kind == JobKind.Extract) job.leftovers = hasFiles(File(download, job.folder)) }
            }.onSuccess {
                job.stats = it
                job.state = JobState.Finished
            }.onFailure { e ->
                job.state = if ((e as? FurlException)?.code == FurlException.CANCELLED) JobState.Cancelled else JobState.Failed
                job.error = if (e is FurlException) wordsFor(e, job.what) else e.message.orEmpty()
            }
        }
    }

    /** Folders that nothing has got into go away again; `delete` leaves those alone that hold something. */
    private fun hasFiles(folder: File): Boolean {
        folder.walkBottomUp().filter { it.isDirectory }.forEach { it.delete() }
        return folder.exists()
    }

    private val looks = File(app.cacheDir, "looked-at")
    fun lookAt(archive: Archive, item: Item) {
        val index = item.index ?: return
        val job = Native.newJob()
        scope.launch {
            withContext(Dispatchers.IO) {
                runCatching {
                    looks.deleteRecursively()
                    looks.mkdirs()
                    Native.extract(archive.about.handle, job, looks.path, item.path.substringBeforeLast('/', ""), listOf(index))
                    File(looks, item.name).also { if (!it.isFile) throw java.io.FileNotFoundException() }
                }.also { Native.endJob(job) }
            }.onSuccess { lookAt = it }.onFailure { message = wordsFor(it, item.name) }
        }
    }

    // ---- the list of recent archives

    private fun remember(a: Archive) = remember(a.source, a.name, a.about.unpacked, a.about.packed, a.stripes)
    private fun lasts(uri: Uri) = uri.scheme == "file" || app.contentResolver.persistedUriPermissions.any { it.uri == uri && it.isReadPermission }
    fun rememberArchives(on: Boolean) {
        settings.remember = on
        if (!on) { recent.clear(); save() }
    }
    private fun remember(source: String, name: String, unpacked: Long, packed: Long, stripes: List<Stripe>) {
        if (!settings.remember) return
        recent.removeAll { it.source == source }
        recent.add(0, Recent(source, name, smaller(unpacked, packed), packed, System.currentTimeMillis(), simplify(stripes, 5)))
        while (recent.size > 20) recent.removeAt(recent.size - 1)
        save()
    }
    fun forget(r: Recent) { recent.remove(r); save() }
    private fun save() {
        val all = JSONArray(recent.map { r ->
            JSONObject().put("source", r.source).put("name", r.name).put("smaller", r.smaller).put("packed", r.packed).put("at", r.at)
                .put("stripes", JSONArray(r.stripes.map { JSONArray(listOf(it.kind.ordinal, it.share.toDouble())) }))
        }).toString()
        scope.launch(Dispatchers.IO) { runCatching { File(list.path + ".new").run { writeText(all); renameTo(list) } } }
    }
    private fun read(text: String) = JSONArray(text).let { all ->
        for (i in 0 until all.length()) all.getJSONObject(i).run {
            val s = getJSONArray("stripes")
            val stripes = List(s.length()) { k -> s.getJSONArray(k).let { Stripe(Kind.entries[it.getInt(0)], it.getDouble(1).toFloat()) } }
            recent += Recent(getString("source"), getString("name"), getInt("smaller"), getLong("packed"), getLong("at"), stripes)
        }
    }
}
