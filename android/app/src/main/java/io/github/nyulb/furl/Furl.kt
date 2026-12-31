package io.github.nyulb.furl

import android.app.Application
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.media.MediaScannerConnection
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import android.provider.OpenableColumns
import android.system.Os
import android.system.OsConstants
import android.widget.Toast
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.io.File
import java.util.Locale
import kotlin.concurrent.thread
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

class FurlApplication : Application() {
    val furl by lazy { Furl(this) }
    override fun onCreate() { super.onCreate(); speakOneLanguage() }
    override fun onConfigurationChanged(newConfig: Configuration) { super.onConfigurationChanged(newConfig); speakOneLanguage() }
}
/** The words are those of the system's language, or English if we do not know that one. Dates and numbers follow the words, or there would be a German month in an English sentence. */
fun Context.speakOneLanguage() {
    val words = Locale.forLanguageTag(getString(R.string.language_tag))
    if (Locale.getDefault().language != words.language) Locale.setDefault(words)
}

class Recent(val source: String, val name: String, val smaller: Int, val packed: Long, val at: Long, val stripes: List<Stripe>)

sealed interface Screen {
    object Home : Screen
    class Opening(val name: String, val job: Long) : Screen
    class Browse(val archive: Archive) : Screen
    /** Some of its pictures, one at a time. */
    class Look(val archive: Archive, val items: List<Item>, val first: Int) : Screen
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
    Extract(R.string.unfurling, R.string.unfurled_in), Test(R.string.testing, R.string.everything_in_order), Create(R.string.furling, R.string.furled_in),
    Change(R.string.changing, R.string.changed_in), Forget(R.string.changing, R.string.changed_in);
    /** Whether something is rolled up. */
    val furls get() = this == Create || changes
    val changes get() = this == Change || this == Forget
}
/** Something that takes a while. It has either an archive that is there already, or the draft of a new one. `said` is for what is only an errand: when it is over, a short message is all there is to it. */
class Job(val kind: JobKind, val archive: Archive?, val draft: Draft?, val what: String, val said: String?, val lent: List<Uri>, settings: Settings) {
    val stripes = archive?.stripes ?: draft!!.stripes
    /** Where it goes, for people and for the app that shows folders. */
    var folder by mutableStateOf("")
    var where: Uri? = null
    /** The new archive, for others. */
    var made: Uri? by mutableStateOf(null)
    var packed by mutableLongStateOf(0L)
    /** The archive as it is after a change. */
    var next: Archive? = null
    val number = Native.newJob(settings.threads, settings.prove)
    var state by mutableStateOf(JobState.Running)
    var paused by mutableStateOf(false)
    var stats: Native.Stats? by mutableStateOf(null)
    var error by mutableStateOf("")
    /** Whether a job that came to no good end has left something in its folder. */
    var leftovers by mutableStateOf(false)

    // what the app has to copy itself, before the engine begins or when it is done
    @Volatile var toCarry = 0L
    @Volatile private var carried = 0L
    @Volatile private var carrying = ""
    @Volatile private var stopped = false
    private val began = SystemClock.elapsedRealtime()
    /** How long it has taken, with what the engine knows nothing of. */
    var seconds = 0.0
        private set
    fun end(with: Native.Stats) {
        stats = with
        seconds = if (toCarry == 0L) with.seconds else (SystemClock.elapsedRealtime() - began) / 1000.0
        state = JobState.Finished
    }
    fun carry(bytes: Long, name: String) {
        while (paused && !stopped) Thread.sleep(50)
        if (stopped) throw FurlException(FurlException.CANCELLED, "")
        carried += bytes
        carrying = name
    }
    val hasCarried get() = carried > 0
    private var first: Native.Progress? = null
    /** Seconds that are left of this, or null as long as nobody can tell. It goes by the pace since the first bytes were done, for the look at the files before that says nothing about it. */
    @Synchronized fun left(p: Native.Progress): Double? {
        if (!p.hasBegun) return null
        val f = first ?: p.also { first = it }
        val (time, done) = p.seconds - f.seconds to p.done - f.done
        return if (time > 1 && done > p.total / 50) time * (p.total - p.done) / done else null
    }
    fun progress(): Native.Progress? {
        val p = runCatching { Native.progress(number) }.getOrNull() ?: return null
        if (toCarry == 0L) return p
        val engine = if (p.total > 0) p.total else toCarry
        return Native.Progress(p.phase, engine + toCarry, p.done + carried, p.filesTotal, p.filesDone, (SystemClock.elapsedRealtime() - began) / 1000.0, carrying.ifEmpty { p.current })
    }
    fun cancel() { stopped = true; runCatching { Native.stop(number) } }
    fun pause(on: Boolean) {
        paused = on
        if (on) Native.pause(number) else Native.resume(number)
    }
}
/** Something to say yes or no to. */
class Ask(val title: String, val note: String, val yes: String, val danger: Boolean = false, val go: () -> Unit)
private class PlaceGone(cause: Throwable) : Exception(cause)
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
    var ask: Ask? by mutableStateOf(null)
    /** Where somebody is in the archive, and what is chosen there. */
    var folder by mutableStateOf("")
        private set
    val chosen = mutableStateListOf<String>()
    /** What somebody looks for in the archive, if they do. */
    var search: TextFieldState? by mutableStateOf(null)
        private set
    /** How far down somebody is in each folder. */
    private val lists = HashMap<String, LazyListState>()
    fun listOf(folder: String) = lists.getOrPut(folder) { LazyListState() }
    /** What has just been added, so that people see it. */
    var newest: String? by mutableStateOf(null)
    /** Whether files are being looked up that are to go into the archive. */
    var looking by mutableStateOf(false)
        private set
    val settings = Settings(app)
    /** What is being done, or has been and somebody still looks at it. */
    var job: Job? by mutableStateOf(null)
        private set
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
    private fun wordsFor(e: Throwable, name: String) = if (e.isDiskFull()) text(R.string.no_space) else if (e is PlaceGone) text(R.string.place_gone, settings.place.label) else when ((e as? FurlException)?.code) {
        FurlException.NOT_AN_ARCHIVE, FurlException.UNSUPPORTED -> if ("libarchive" in e.message.orEmpty() || e.code == FurlException.NOT_AN_ARCHIVE) text(R.string.only_furl, name) else e.message!!
        FurlException.WRONG_PASSWORD -> text(R.string.wrong_password)
        null -> text(R.string.cannot_open)
        else -> e.message!!
    }

    // ---- opening

    /** `real` is where the system has it, if that is a place to which we may go ourselves. */
    private class Source(val path: String, val real: File?, val close: () -> Unit)
    private fun realPath(file: ParcelFileDescriptor): File? = runCatching {
        // one way to the storage of the phone among several that the system has for itself
        val path = File(Os.readlink("/proc/self/fd/${file.fd}").replace(Regex("^/(?:mnt/(?:user|pass_through)/\\d+/emulated|data/media)/"), "/storage/emulated/"))
        path.takeIf { it.isFile && it.length() == file.statSize && it.lastModified() / 1000 == Os.fstat(file.fileDescriptor).st_mtime }
    }.getOrNull()
    /** The engine jumps about in an archive. What a cloud or another app only sends from front to back is copied first. */
    private fun sourceOf(uri: Uri): Source {
        val file: ParcelFileDescriptor = app.contentResolver.openFileDescriptor(uri, "r") ?: throw java.io.FileNotFoundException()
        if (OsConstants.S_ISREG(Os.fstat(file.fileDescriptor).st_mode)) return Source("/proc/self/fd/${file.fd}", realPath(file)) { file.close() }
        val copy = File.createTempFile("archive", ".furl", app.cacheDir)
        ParcelFileDescriptor.AutoCloseInputStream(file).use { from -> copy.outputStream().use { from.copyTo(it) } }
        return Source(copy.path, null) { copy.delete() }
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
            ask = null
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
    private fun load(job: Long, source: String, name: String, password: String, version: Int): Archive {
        val from = sourceOf(Uri.parse(source))
        try {
            val about = Native.open(job, from.path, name, password, version)
            return Archive(source, name, about, Native.entries(about.handle), password, from.real, from.close)
        } catch (e: Throwable) {
            from.close()
            throw e
        }
    }
    /** Version 0 is what is in it now. */
    fun open(source: String, knownName: String?, with: String, version: Int = 0) {
        password = null
        val job = Native.newJob()
        val opening = Screen.Opening(knownName ?: "", job)
        if (this.job != null) return Native.endJob(job)
        leaveArchive()
        screen = opening
        scope.launch {
            var name = knownName ?: ""
            val result = withContext(Dispatchers.IO) {
                runCatching {
                    if (name.isEmpty()) name = nameOf(Uri.parse(source))
                    load(job, source, name, with, version)
                }.also { Native.endJob(job) }
            }
            // somebody may have gone back meanwhile
            if (screen !== opening) return@launch result.fold({ it.close() }, {})
            result.onSuccess {
                folder = ""
                lists.clear()
                screen = Screen.Browse(it)
                // what another app has lent for now cannot be opened again from a list
                if (version == 0 && lasts(Uri.parse(source))) remember(it)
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
    fun show(archive: Archive, version: Int) { if (job == null) open(archive.source, archive.name, archive.password, version) }

    // ---- moving about

    fun show(page: Screen) { screen = page }
    fun enter(path: String) {
        chosen.clear()
        search = null
        // whoever comes back finds the list as it was, and whoever goes in begins at the top
        if (path.startsWith(folder)) lists.remove(path)
        folder = path
    }
    /** These are the pictures around it. */
    fun lookThrough(archive: Archive, items: List<Item>, at: Item) { if (job == null) screen = Screen.Look(archive, items, items.indexOf(at)) }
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
                !s.archive.isLatest -> show(s.archive, 0)
                else -> { leaveArchive(); screen = Screen.Home }
            }
            is Screen.Look -> screen = Screen.Browse(s.archive)
            is Screen.Create, Screen.Settings -> screen = Screen.Home
            Screen.About -> screen = Screen.Settings
            is Screen.Reading -> screen = Screen.About
            is Screen.Work -> if (s.job.state != JobState.Running) leaveJob(s.job)
        }
        return true
    }
    fun leaveJob(job: Job) {
        Native.endJob(job.number)
        this.job = null
        chosen.clear()
        val archive = if (job.kind.changes) job.next else job.archive
        screen = when {
            archive != null -> Screen.Browse(archive)
            job.archive != null -> { message = text(R.string.cannot_open); Screen.Home }
            // what has been chosen is still there if it did not work
            job.state == JobState.Finished -> Screen.Home
            else -> Screen.Create(job.draft!!)
        }
        if (archive != null) while (!archive.hasFolder(folder)) folder = folder.substringBeforeLast('/', "")
    }
    private fun leaveArchive() {
        chosen.clear()
        search = null
        val archive = when (val s = screen) { is Screen.Browse -> s.archive; is Screen.Look -> s.archive; else -> null }
        archive?.let { a -> scope.launch(Dispatchers.IO) { a.close() } }
    }

    // ---- working

    private val began = System.currentTimeMillis()
    /** Where things are put together that go to a place which only the system can write to. */
    private val staged = File(app.cacheDir, "staged")

    /** What is left of an archive, or was copied to be read, when the system has ended the app in the middle of it. */
    private fun clearAway() {
        val unfinished = Regex(""".+\.furl\.\d+-\d+-\d+\.tmp""")
        for (folder in setOf(Place.own(), runCatching { settings.place.folder() }.getOrNull())) folder?.listFiles { f -> f.isFile && f.lastModified() < began && unfinished.matches(f.name) }?.forEach { it.delete() }
        app.cacheDir.listFiles { f -> f.lastModified() < began && (f.name == staged.name || f.extension == "tmp" || f.extension == "furl") }?.forEach { it.deleteRecursively() }
        // leave to read what nobody will ask for any more; Android only remembers so many
        val listed = recent.map { it.source } + settings.places.map { it.tree.toString() }
        for (p in app.contentResolver.persistedUriPermissions) if (listed.none { covers(p.uri, it) })
            runCatching { app.contentResolver.releasePersistableUriPermission(p.uri, (if (p.isReadPermission) Intent.FLAG_GRANT_READ_URI_PERMISSION else 0) or (if (p.isWritePermission) Intent.FLAG_GRANT_WRITE_URI_PERMISSION else 0)) }
    }
    /** Leave for a folder is leave for all that is in it. */
    private fun covers(given: Uri, wanted: String) = given.toString().let { wanted == it || wanted.startsWith("$it/document/") }

    fun choosePlace(tree: Uri) {
        runCatching { app.contentResolver.takePersistableUriPermission(tree, Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION) }
            .onSuccess { settings.place = Place.of(tree) }.onFailure { message = text(R.string.place_gone, Place.of(tree).label) }
    }
    /** Lets `make` put something into the place that somebody has chosen, under a name that is not there yet: so nothing is ever replaced. `bytes` is about how much it will be. */
    private fun <T> putInPlace(job: Job, title: String, end: String, bytes: Long, make: (File) -> T): Pair<T, Uri> {
        val place = settings.place
        fun found(name: String) { job.folder = "${place.label}/$name"; job.where = place.uriOf(name) }
        place.folder()?.let { folder ->
            val to = File(folder, freeName(title, end) { File(folder, it).exists() })
            found(to.name)
            return make(to).also { seen(to) } to Uri.fromFile(to)
        }
        val mover = Mover(app, place, job::carry)
        val there = runCatching { mover.names() }.getOrElse { throw PlaceGone(it) }
        staged.deleteRecursively()
        val to = File(staged, freeName(title, end) { it.lowercase() in there })
        found(to.name)
        if (!staged.mkdirs()) throw java.io.IOException(staged.path)
        try {
            job.toCarry = maxOf(bytes, 1)
            val made = make(to)
            job.toCarry = to.walk().filter { it.isFile }.sumOf { it.length() }
            return made to mover.move(to)
        } finally {
            staged.deleteRecursively()
        }
    }

    /** All of the archive if nothing is given. */
    fun unfurl(archive: Archive, items: List<Item>) {
        val within = if (items.isEmpty() || search != null) "" else folder
        val bytes = if (items.isEmpty()) archive.about.unpacked else items.sumOf { it.size }
        work(Job(JobKind.Extract, archive, null, archive.name, null, emptyList(), settings)) { job ->
            var into: File? = null
            try {
                putInPlace(job, archive.title, "", bytes) { to ->
                    into = to
                    if (!to.mkdirs()) throw java.io.IOException(to.path)
                    Native.extract(archive.about.handle, job.number, to.path, within, archive.entriesOf(items))
                }.first
            } catch (e: Throwable) {
                job.leftovers = job.hasCarried || into?.let(::hasFiles) == true
                throw e
            }
        }
    }
    /** Galleries and the like hear of new files. */
    private fun seen(file: File) = MediaScannerConnection.scanFile(app, arrayOf(file.path), null, null)

    /** For somebody who comes from the icon or the tile, wherever the app is. False if there is work to be done first. */
    fun isFree(): Boolean {
        job?.let { if (it.state == JobState.Running) { message = text(R.string.busy); return false } else leaveJob(it) }
        if (screen is Screen.Opening) back()
        ask = null
        password = null
        return true
    }
    fun beginArchive() { if (isFree() && screen !is Screen.Create) { leaveArchive(); newArchive() } }
    fun sortBy(by: By) {
        settings.order = settings.order.tapped(by)
        // they begin at the top again
        lists.clear()
    }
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
    /** The engine asks for files as it gets to them, several at a time. */
    private fun lend(job: Job, files: List<Picked>) = repeat(8) {
        thread(name = "furl opener") {
            runCatching {
                while (true) {
                    val (ticket, i) = Native.wanted(job.number) ?: break
                    Native.bring(job.number, ticket, app.contentResolver.openForEngine(files[i].uri, app.cacheDir))
                }
            }
        }
    }
    fun create(draft: Draft) {
        val files = draft.items.flatMap { it.all }
        val (level, password, keeps) = Triple(draft.level, draft.password.text.toString(), draft.versions)
        work(Job(JobKind.Create, null, draft, draft.fileName, null, draft.items.map { it.uri }, settings)) { job ->
            val (done, at) = putInPlace(job, job.what.removeSuffix(".furl"), ".furl", draft.size) { to ->
                lend(job, files)
                Native.create(job.number, level, password, to.path, keeps, files)
            }
            val name = job.folder.substringAfterLast('/')
            // others get it by way of the system, or of us
            val made = if (at.scheme == "file" && settings.place.tree != null) settings.place.treeUriOf(name) else at
            withContext(Dispatchers.Main) {
                job.made = made
                job.packed = done.packed
                remember(at.toString(), name, done.stats.bytes, done.packed, job.stripes)
            }
            done.stats
        }
    }
    fun test(archive: Archive) = work(Job(JobKind.Test, archive, null, archive.name, null, emptyList(), settings)) { Native.test(archive.about.handle, it.number) }

    private fun work(job: Job, run: suspend (Job) -> Native.Stats) {
        if (this.job != null || (screen !is Screen.Browse && screen !is Screen.Look && screen !is Screen.Create)) return Native.endJob(job.number)
        this.job = job
        fun show() {
            if (this.job !== job) return
            screen = Screen.Work(job)
            if (job.state == JobState.Running) WorkService.start(app, job.lent)
        }
        if (job.said == null) show()
        // an errand is mostly over before anybody could read what it is about
        else scope.launch { delay(400); show() }
        scope.launch {
            withContext(Dispatchers.IO) { runCatching { run(job) } }.onSuccess {
                job.end(it)
            }.onFailure { e ->
                job.state = if ((e as? FurlException)?.code == FurlException.CANCELLED) JobState.Cancelled else JobState.Failed
                job.error = if (job.state == JobState.Cancelled) "" else if (e is FurlException || e is PlaceGone || e.isDiskFull()) wordsFor(e, job.what) else e.message.orEmpty()
            }
            if (job.said == null) return@launch
            val went = job.state == JobState.Finished && job.stats!!.run { skippedCount == 0 && !diskFails && !memoryFails }
            if (!went && job.state != JobState.Cancelled) return@launch show()
            leaveJob(job)
            if (went && visible) Toast.makeText(app, job.said, Toast.LENGTH_SHORT).show()
        }
    }

    // ---- changing

    private fun items(n: Int) = app.resources.getQuantityString(R.plurals.items, n, count(n))
    /** Changes the archive where it is. If only others may do that, a copy of it is changed instead, once somebody has said yes to that: what cannot be put back in one go is never written over. */
    private fun alter(archive: Archive, kind: JobKind, said: String, lent: List<Uri>, change: (Job, String) -> Native.Stats) {
        fun go(there: File?) = work(Job(kind, archive, null, archive.name, said, lent, settings)) { job ->
            val file = there ?: copyOf(archive, job)
            // from here on nobody has it open
            archive.letGo()
            val done = runCatching { change(job, file.path) }
            val again = Native.newJob()
            try {
                if (done.isSuccess) {
                    job.next = load(again, Uri.fromFile(file).toString(), file.name, archive.password, 0)
                    seen(file)
                    withContext(Dispatchers.Main) {
                        // the system may know what is there now by another number
                        if (there != null) recent.removeAll { it.source == archive.source }
                        remember(job.next!!)
                    }
                } else {
                    if (there == null) file.delete()
                    job.next = load(again, archive.source, archive.name, archive.password, if (archive.isLatest) 0 else archive.about.version)
                }
            } catch (e: Throwable) {
                if (done.isSuccess) throw e
            } finally {
                Native.endJob(again)
            }
            done.getOrThrow()
        }
        scope.launch {
            val there = withContext(Dispatchers.IO) { archive.path?.takeIf { it.canWrite() && Place.takesFiles(it.parentFile!!) } }
            if (there != null) go(there)
            else ask = Ask(text(R.string.change_copy, archive.name), text(R.string.change_copy_note), text(R.string.make_copy)) { go(null) }
        }
    }
    private fun copyOf(archive: Archive, job: Job): File {
        val folder = Place.own().also { it.mkdirs() }
        val file = File(folder, freeName(archive.title, ".furl") { File(folder, it).exists() })
        // the name says what it is if it is still there tomorrow, see `clearAway`
        val half = File(folder, "${file.name}.0-0-0.tmp")
        job.toCarry = maxOf(archive.about.packed, 1)
        try {
            app.contentResolver.openInputStream(Uri.parse(archive.source))!!.use { from -> half.outputStream().use { copy(from, it, file.name, job::carry) } }
            if (!half.renameTo(file)) throw java.io.IOException(file.path)
        } catch (e: Throwable) {
            half.delete()
            // nothing has happened to it so far
            job.next = archive
            throw e
        }
        return file
    }
    fun addFilesTo(archive: Archive, uris: List<Uri>) = addTo(archive) { app.contentResolver.files(uris) }
    fun addFolderTo(archive: Archive, tree: Uri) = addTo(archive) {
        runCatching { app.contentResolver.takePersistableUriPermission(tree, Intent.FLAG_GRANT_READ_URI_PERMISSION) }
        listOf(app.contentResolver.folder(tree))
    }
    /** Into the folder that is on screen. */
    private fun addTo(archive: Archive, look: () -> List<Chosen>) {
        if (job != null || looking) return
        looking = true
        scope.launch {
            val found = withContext(Dispatchers.IO) { runCatching(look) }
            looking = false
            if ((screen as? Screen.Browse)?.archive !== archive) return@launch
            val new = found.getOrElse { message = text(R.string.cannot_read_folder); return@launch }
            val prefix = if (folder.isEmpty()) "" else "$folder/"
            val files = new.flatMap { it.all }.map { Picked(it.uri, prefix + it.path, it.kind, it.size, it.modified) }
            val there = archive.itemsIn(folder).mapTo(HashSet()) { it.name to it.isFolder }
            val replaced = new.count { (it.name to it.isFolder) in there }
            val what = new.singleOrNull()?.name ?: items(new.size)
            val go = {
                alter(archive, JobKind.Change, text(R.string.added, what), new.map { it.uri }) { job, path ->
                    lend(job, files)
                    Native.change(job.number, archive.about.handle, path, archive.password, files, emptyList()).also { newest = prefix + new.last().name }
                }
            }
            if (replaced == 0) go()
            else ask = Ask(text(R.string.replace_what, if (new.size == 1) what else items(replaced)), text(R.string.replace_note), text(R.string.replace)) { go() }
        }
    }
    fun delete(archive: Archive, items: List<Item>) {
        val what = items.singleOrNull()?.name ?: items(items.size)
        val note = text(R.string.delete_note) + " " + if (archive.about.versions.isEmpty()) text(R.string.no_way_back) + "\n\n" + text(R.string.may_stay_as_large) else text(R.string.earlier_versions_stay)
        ask = Ask(text(R.string.delete_what, what), note, text(R.string.delete), true) {
            // an archive can have a file with the name of a folder
            val paths = items.map { if (it.isFolder) it.path + "/" else it.path }
            alter(archive, JobKind.Change, text(R.string.deleted, what), emptyList()) { job, path ->
                Native.change(job.number, archive.about.handle, path, archive.password, emptyList(), paths)
            }
        }
    }
    fun forgetVersion(archive: Archive, version: Native.Version) {
        ask = Ask(text(R.string.delete_version, count(version.number)), text(R.string.delete_version_note), text(R.string.delete), true) {
            alter(archive, JobKind.Forget, text(R.string.deleted, text(R.string.version_number, count(version.number))), emptyList()) { job, path ->
                Native.forget(job.number, archive.about.handle, path, archive.password, listOf(version.number))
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
        if (this.job != null) return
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
    private fun lasts(uri: Uri) = uri.scheme == "file" || app.contentResolver.persistedUriPermissions.any { it.isReadPermission && covers(it.uri, uri.toString()) }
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
