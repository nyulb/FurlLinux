package io.github.nyulb.furl

import android.content.ContentResolver
import android.database.Cursor
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import android.system.Os
import android.system.OsConstants
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.io.File

/** A file or folder that is to go into an archive, and its path there. `kind` is null for a folder. */
class Picked(val uri: Uri, val path: String, val kind: Kind?, val size: Long, val modified: Long)

/** What somebody has chosen in one go: a file, or a folder with all that is in it. */
class Chosen(val uri: Uri, val name: String, val isFolder: Boolean, val all: List<Picked>) {
    val files = all.count { it.kind != null }
    val size = all.sumOf { it.size }
}

/** An archive that is about to be made. */
class Draft(level: Int) {
    val items = mutableStateListOf<Chosen>()
    val name = TextFieldState()
    val password = TextFieldState()
    /** As the engine counts them: 1 is fast, 4 is ultra. */
    var level by mutableIntStateOf(level)
    /** Whether the archive is to keep what it had whenever it is changed. */
    var versions by mutableStateOf(false)
    /** How many folders are being looked through. */
    var looking by mutableIntStateOf(0)
    private var given by mutableStateOf("")

    val files by derivedStateOf { items.sumOf { it.files } }
    val size by derivedStateOf { items.sumOf { it.size } }
    val stripes by derivedStateOf { stripesOf(items.flatMap { it.all }.sortedBy { it.path }.mapNotNull { p -> p.kind?.let { it to p.size } }) }

    fun add(more: List<Chosen>) {
        val known = items.mapTo(HashSet()) { it.uri }
        items += more.filter { known.add(it.uri) }
        suggest()
    }
    fun remove(item: Chosen) { items.remove(item); suggest() }
    /** A name that somebody has typed stays. */
    private fun suggest() {
        if (name.text.toString() != given) return
        val only = items.singleOrNull()
        given = when {
            items.isEmpty() -> ""
            only == null -> "Archive"
            only.isFolder -> only.name
            else -> only.name.substringBeforeLast('.').ifEmpty { only.name }
        }
        name.setTextAndPlaceCursorAtEnd(given)
    }
    /** What the disk takes. */
    val fileName get() = name.text.toString().trim().removeSuffix(".furl").map { if (it < ' ' || it in "/\\:*?\"<>|") '_' else it }
        .joinToString("").trimEnd('.', ' ').take(80).ifBlank { "Archive" } + ".furl"
}

// ---- what the system's file picker gives

private fun Cursor.text(column: String) = getColumnIndex(column).let { if (it < 0 || isNull(it)) null else getString(it) }
private fun Cursor.number(column: String) = getColumnIndex(column).let { if (it < 0 || isNull(it)) null else getLong(it) }
/** Such things can only be exported as something else, like the documents of an office in a cloud. */
private fun Cursor.isVirtual() = (number(Document.COLUMN_FLAGS) ?: 0) and Document.FLAG_VIRTUAL_DOCUMENT.toLong() != 0L

private class Raw(val uri: Uri, val path: String, val folder: Boolean, val size: Long, val modified: Long)
private fun ContentResolver.raw(c: Cursor, uri: Uri, path: String): Raw {
    val folder = c.text(Document.COLUMN_MIME_TYPE) == Document.MIME_TYPE_DIR
    // whoever does not tell the size may still know it of the open file
    val size = if (folder) 0 else c.number(Document.COLUMN_SIZE)
        ?: runCatching { openFileDescriptor(uri, "r")?.use { it.statSize } }.getOrNull()?.coerceAtLeast(0) ?: 0
    return Raw(uri, path, folder, size, c.number(Document.COLUMN_LAST_MODIFIED)?.takeIf { it > 0 } ?: System.currentTimeMillis())
}
private fun known(all: List<Raw>): List<Picked> {
    val kinds = Native.kinds(all.map { it.path })
    return all.mapIndexed { i, r -> Picked(r.uri, r.path, if (r.folder) null else kinds[i], r.size, r.modified) }
}
private fun plain(name: String) = name.replace('/', '_').replace('\\', '_')

fun ContentResolver.files(uris: List<Uri>): List<Chosen> {
    val all = uris.map { uri ->
        val fallback = plain(uri.lastPathSegment?.substringAfterLast('/') ?: "file")
        runCatching { query(uri, null, null, null, null)?.use { if (it.moveToFirst()) raw(it, uri, plain(it.text(Document.COLUMN_DISPLAY_NAME) ?: fallback)) else null } }.getOrNull()
            ?: Raw(uri, fallback, false, 0, System.currentTimeMillis())
    }
    return known(all).map { Chosen(it.uri, it.path, false, listOf(it)) }
}

/** A folder and everything below it. */
fun ContentResolver.folder(tree: Uri): Chosen {
    val top = DocumentsContract.getTreeDocumentId(tree)
    val columns = arrayOf(Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME, Document.COLUMN_MIME_TYPE, Document.COLUMN_SIZE, Document.COLUMN_LAST_MODIFIED, Document.COLUMN_FLAGS)
    val own = DocumentsContract.buildDocumentUriUsingTree(tree, top)
    val all = ArrayList<Raw>()
    query(own, columns, null, null, null)!!.use { it.moveToFirst(); all += raw(it, own, plain(it.text(Document.COLUMN_DISPLAY_NAME) ?: "folder")) }
    val name = all[0].path
    val open = ArrayDeque(listOf(top to name))
    while (open.isNotEmpty()) {
        val (id, path) = open.removeFirst()
        query(DocumentsContract.buildChildDocumentsUriUsingTree(tree, id), columns, null, null, null)?.use { c ->
            while (c.moveToNext()) {
                if (c.isVirtual()) continue
                val child = c.text(Document.COLUMN_DOCUMENT_ID) ?: continue
                val r = raw(c, DocumentsContract.buildDocumentUriUsingTree(tree, child), path + "/" + plain(c.text(Document.COLUMN_DISPLAY_NAME) ?: continue))
                all += r
                if (r.folder) open += child to r.path
            }
        }
    }
    return Chosen(tree, name, true, known(all))
}

/** For the engine, which jumps about in files and closes them itself. What only comes from front to back is copied first; the copy has no name any more. -1 if it cannot be opened. */
fun ContentResolver.openForEngine(uri: Uri, cache: File): Int = runCatching {
    val file = openFileDescriptor(uri, "r") ?: return -1
    if (OsConstants.S_ISREG(Os.fstat(file.fileDescriptor).st_mode)) return file.detachFd()
    val copy = File.createTempFile("file", null, cache)
    try {
        ParcelFileDescriptor.AutoCloseInputStream(file).use { from -> copy.outputStream().use { from.copyTo(it) } }
        ParcelFileDescriptor.open(copy, ParcelFileDescriptor.MODE_READ_ONLY).detachFd()
    } finally {
        copy.delete()
    }
}.getOrDefault(-1)
