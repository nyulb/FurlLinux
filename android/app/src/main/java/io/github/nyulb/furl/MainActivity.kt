package io.github.nyulb.furl

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.DocumentsContract
import android.webkit.MimeTypeMap
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import androidx.core.content.FileProvider
import androidx.core.content.IntentCompat
import java.io.File

class MainActivity : ComponentActivity() {
    private val furl get() = (application as FurlApplication).furl
    private val choose = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri -> uri?.let(furl::open) }
    private val draft get() = (furl.screen as? Screen.Create)?.draft
    private val archive get() = (furl.screen as? Screen.Browse)?.archive
    private val addFiles = registerForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { all -> if (all.isNotEmpty()) draft?.let { furl.addFiles(it, all) } ?: archive?.let { furl.addFilesTo(it, all) } }
    private val addFolder = registerForActivityResult(ActivityResultContracts.OpenDocumentTree()) { tree -> if (tree != null) draft?.let { furl.addFolder(it, tree) } ?: archive?.let { furl.addFolderTo(it, tree) } }
    private val place = registerForActivityResult(ActivityResultContracts.OpenDocumentTree()) { tree -> tree?.let(furl::choosePlace) }
    private val notify = registerForActivityResult(ActivityResultContracts.RequestPermission()) { }
    private var afterwards: (() -> Unit)? = null
    private val allow = registerForActivityResult(ActivityResultContracts.RequestPermission()) { given ->
        if (given) afterwards?.invoke() else furl.message = getString(R.string.needs_storage)
        afterwards = null
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        speakOneLanguage()
        // not again when the window only comes back
        if (savedInstanceState == null) take(intent)
        setContent {
            val dark = furl.settings.isDark()
            // pictures lie on black, whatever the theme
            val black = dark || furl.screen is Screen.Look
            LaunchedEffect(black) {
                enableEdgeToEdge(SystemBarStyle.auto(Color.TRANSPARENT, Color.TRANSPARENT) { black }, SystemBarStyle.auto(Color.argb(0xE6, 0xFF, 0xFF, 0xFF), Color.argb(0x80, 0x1B, 0x1B, 0x1B)) { black })
            }
            FurlTheme(dark) {
                val screen = furl.screen
                // work goes on out of sight
                BackHandler(screen !is Screen.Home) { if (furl.job?.state == JobState.Running) moveTaskToBack(true) else furl.back() }
                LaunchedEffect(furl.lookAt) { furl.lookAt?.let { furl.lookAt = null; look(it) } }
                Box(Modifier.fillMaxSize().background(LocalColors.current.bg)) {
                    // an archive that has been changed is still the one that was there
                    AnimatedContent(screen, contentKey = { if (it is Screen.Browse) "archive" else it }, transitionSpec = { fadeIn() togetherWith fadeOut() }, label = "screen") {
                        when (it) {
                            Screen.Home -> HomeScreen(furl, furl::newArchive) { choose.launch(arrayOf("*/*")) }
                            is Screen.Opening -> OpeningScreen(it.name) { furl.back() }
                            is Screen.Browse -> ArchiveScreen(furl, it.archive, ::mayWrite, { place.launch(null) }, { addFiles.launch(arrayOf("*/*")) }) { addFolder.launch(null) }
                            is Screen.Look -> LookScreen(furl, it, ::mayWrite)
                            is Screen.Create -> CreateScreen(it.draft, furl.settings, { furl.back() }, { place.launch(null) }, { addFiles.launch(arrayOf("*/*")) }, { addFolder.launch(null) }) { mayWrite { furl.create(it.draft) } }
                            Screen.Settings -> SettingsScreen(furl, ::start)
                            Screen.About -> AboutScreen(furl, ::start)
                            is Screen.Reading -> NoticeScreen(it.notice) { furl.back() }
                            is Screen.Work -> JobScreen(it.job, { furl.leaveJob(it.job) }, ::showFolder, ::share, ::askToNotify)
                        }
                    }
                }
                furl.password?.let { PasswordDialog(it, furl::forgetQuestion) { word -> furl.open(it.source, it.name, word) } }
                furl.ask?.let { AskDialog(it) { furl.ask = null } }
                furl.message?.let { MessageDialog(it) { furl.message = null } }
            }
        }
    }

    override fun onNewIntent(intent: Intent) { super.onNewIntent(intent); setIntent(intent); take(intent) }
    /** What another app wants us to pack or to open. It can say anything, so only files that it has lent us are looked at, and none that it knows the path of. */
    private fun take(from: Intent) {
        // from the list of recent apps: that was long ago
        if (from.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return
        val files = when (from.action) {
            PACK -> return furl.beginArchive()
            OPEN -> return if (furl.isFree()) choose.launch(arrayOf("*/*")) else {}
            Intent.ACTION_VIEW -> listOf(from.data)
            Intent.ACTION_SEND -> listOf(runCatching { IntentCompat.getParcelableExtra(from, Intent.EXTRA_STREAM, Uri::class.java) }.getOrNull())
            Intent.ACTION_SEND_MULTIPLE -> runCatching { IntentCompat.getParcelableArrayListExtra(from, Intent.EXTRA_STREAM, Uri::class.java) }.getOrNull().orEmpty()
            else -> return
        }
        furl.receive(files.filterNotNull().filter { it.scheme == "content" }.distinct(), from.action == Intent.ACTION_VIEW)
    }

    override fun onStart() { super.onStart(); furl.visible = true; WorkService.forgetEnd(this) }
    override fun onStop() { furl.visible = false; super.onStop() }

    /** Once, and only when something takes long enough for somebody to go elsewhere. */
    private fun askToNotify() {
        val asked = getPreferences(MODE_PRIVATE)
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU || asked.getBoolean("notify", false)) return
        asked.edit().putBoolean("notify", true).apply()
        if (checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) notify.launch(Manifest.permission.POST_NOTIFICATIONS)
    }
    /** Old versions of Android ask before anything may be put into Download. */
    private fun mayWrite(then: () -> Unit) {
        val permission = Manifest.permission.WRITE_EXTERNAL_STORAGE
        if (Build.VERSION.SDK_INT > Build.VERSION_CODES.Q || checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED) return then()
        afterwards = then
        allow.launch(permission)
    }
    private fun look(file: File) {
        val uri = FileProvider.getUriForFile(this, "$packageName.files", file)
        val type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(file.extension.lowercase()) ?: "application/octet-stream"
        start(Intent(Intent.ACTION_VIEW).setDataAndType(uri, type).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION))
    }
    private fun share(archive: Uri) {
        val uri = if (archive.scheme == "file") FileProvider.getUriForFile(this, "$packageName.files", File(archive.path!!)) else archive
        val send = Intent(Intent.ACTION_SEND).setType("application/octet-stream").putExtra(Intent.EXTRA_STREAM, uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        send.clipData = ClipData.newRawUri(null, uri)
        start(Intent.createChooser(send, null))
    }
    private fun showFolder(folder: Uri) =
        start(Intent(Intent.ACTION_VIEW).setDataAndType(folder, DocumentsContract.Document.MIME_TYPE_DIR).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION))
    private fun start(what: Intent) = try {
        startActivity(what)
    } catch (_: ActivityNotFoundException) {
        furl.message = getString(R.string.no_app)
    } catch (_: SecurityException) {
        furl.message = getString(R.string.no_app)
    }

    companion object {
        // from the icon of the app and the tile; `shortcuts.xml` has them as well
        const val PACK = "io.github.nyulb.furl.PACK"
        const val OPEN = "io.github.nyulb.furl.OPEN"
    }
}
