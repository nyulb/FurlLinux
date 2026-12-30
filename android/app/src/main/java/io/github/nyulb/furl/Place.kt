package io.github.nyulb.furl

import android.content.ContentResolver
import android.content.Context
import android.net.Uri
import android.os.Environment
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import android.system.ErrnoException
import android.system.OsConstants
import java.io.File
import java.io.IOException

private const val STORAGE = "com.android.externalstorage.documents"

/** A folder into which archives go, and what comes out of them. `tree` is what the system gave us for it, and null for Furl's own below Download. */
class Place(val tree: Uri?, val label: String) {
    private val id get() = DocumentsContract.getTreeDocumentId(tree)
    /** The way to it on the disk, if the engine can put its files there by itself: Android lets it do so in Download and Documents, and only asks an app to go through it elsewhere. */
    fun folder(): File? {
        if (tree == null) return own().takeIf { it.isDirectory || it.mkdirs() } ?: throw IOException(own().path)
        if (tree.authority != STORAGE) return null
        val (disk, path) = id.split(':', limit = 2).let { if (it.size == 2) it[0] to it[1] else return null }
        val top = when (disk) {
            "primary" -> @Suppress("DEPRECATION") Environment.getExternalStorageDirectory()
            "home" -> @Suppress("DEPRECATION") Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOCUMENTS)
            else -> File("/storage/$disk")
        }
        return File(top, path).takeIf(::takesFiles)
    }
    /** For the app that shows folders, and for the list of archives. */
    fun uriOf(name: String): Uri = if (tree == null) DocumentsContract.buildDocumentUri(STORAGE, "primary:Download/Furl/$name") else DocumentsContract.buildDocumentUri(tree.authority, "$id/$name")
    fun treeUriOf(name: String): Uri = DocumentsContract.buildDocumentUriUsingTree(tree, "$id/$name")
    val top: Uri get() = DocumentsContract.buildDocumentUriUsingTree(tree, id)

    companion object {
        fun own() = File(@Suppress("DEPRECATION") Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS), "Furl")
        fun of(tree: Uri?): Place {
            if (tree == null) return Place(null, "Download/Furl")
            val id = DocumentsContract.getTreeDocumentId(tree)
            val path = id.substringAfter(':', "")
            return Place(tree, if (tree.authority == STORAGE) path.ifEmpty { id.substringBefore(':') } else Uri.decode(path.ifEmpty { id }).substringAfterLast('/'))
        }
        /** Only trying tells. */
        fun takesFiles(folder: File) = folder.isDirectory && runCatching { File.createTempFile("furl", ".tmp", folder).delete() }.getOrDefault(false)
    }
}

/** "Holiday", "Holiday (2)", ... whichever is not there yet. */
fun freeName(title: String, end: String, isThere: (String) -> Boolean) = generateSequence(1) { it + 1 }.map { (if (it == 1) title else "$title ($it)") + end }.first { !isThere(it) }

fun Throwable.isDiskFull() = generateSequence(this) { it.cause }.any { (it is ErrnoException && it.errno == OsConstants.ENOSPC) || (it is FurlException && it.code == FurlException.DISK_FULL) }

/** Puts files into a folder that only the system can write to. */
class Mover(private val context: Context, private val place: Place, private val went: (Long, String) -> Unit) {
    private val files: ContentResolver get() = context.contentResolver
    fun names(): Set<String> {
        val all = HashSet<String>()
        val children = DocumentsContract.buildChildDocumentsUriUsingTree(place.tree, DocumentsContract.getTreeDocumentId(place.tree))
        val c = files.query(children, arrayOf(Document.COLUMN_DISPLAY_NAME), null, null, null) ?: throw IOException(place.label)
        c.use { while (it.moveToNext()) all += it.getString(0).orEmpty().lowercase() }
        return all
    }
    /** Every file goes away here as soon as it is there, so that little is on the phone twice. */
    fun move(what: File, into: Uri = place.top): Uri {
        val type = if (what.isDirectory) Document.MIME_TYPE_DIR else "application/octet-stream"
        val made = DocumentsContract.createDocument(files, into, type, what.name) ?: throw IOException(what.name)
        if (what.isDirectory) for (inside in what.listFiles().orEmpty()) move(inside, made)
        else try {
            files.openOutputStream(made, "w")!!.use { to -> what.inputStream().use { from -> copy(from, to, what.name, went) } }
        } catch (e: Throwable) {
            // half a file is worth nothing
            runCatching { DocumentsContract.deleteDocument(files, made) }
            throw e
        }
        what.delete()
        return made
    }
}
fun copy(from: java.io.InputStream, to: java.io.OutputStream, name: String, went: (Long, String) -> Unit) {
    val room = ByteArray(1 shl 18)
    while (true) {
        val n = from.read(room)
        if (n < 0) return
        to.write(room, 0, n)
        went(n.toLong(), name)
    }
}
