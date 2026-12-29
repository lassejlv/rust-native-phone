package dev.rustnative.phone

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.provider.OpenableColumns
import java.io.File
import java.io.IOException
import org.json.JSONArray
import org.json.JSONObject

internal object Documents {
    private const val PICK = 150
    private const val EXPORT = 151
    private const val OK = 152
    private const val CANCELLED = 153
    private const val BUSY = 154
    private const val UNAVAILABLE = 155
    private const val ACCESS_DENIED = 156
    private const val TOO_LARGE = 157
    private const val FAILED = 158
    private const val MAX_FILES = 32
    private const val MAX_BYTES = 64 * 1024 * 1024

    private val main = Handler(Looper.getMainLooper())
    private var pending: Request? = null

    private class Request(
        val token: Int,
        val kind: Int,
        val multiple: Boolean = false,
        val bytes: ByteArray? = null,
    ) {
        var transferring = false

        fun finish(status: Int, files: String? = null) {
            if (pending !== this) return
            pending = null
            Native.reply(token, kind, status, files)
        }
    }

    fun pick(activity: Activity, token: Int, types: Array<String>, multiple: Boolean) {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = types.singleOrNull() ?: "*/*"
            if (types.size > 1) putExtra(Intent.EXTRA_MIME_TYPES, types)
            putExtra(Intent.EXTRA_ALLOW_MULTIPLE, multiple)
        }
        launch(activity, intent, Request(token, PICK, multiple))
    }

    fun export(activity: Activity, token: Int, name: String, mime: String, bytes: ByteArray) {
        val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = mime
            putExtra(Intent.EXTRA_TITLE, name)
        }
        launch(activity, intent, Request(token, EXPORT, bytes = bytes))
    }

    @Suppress("DEPRECATION")
    private fun launch(activity: Activity, intent: Intent, request: Request) {
        if (pending != null) {
            Native.reply(request.token, request.kind, BUSY, null)
            return
        }
        pending = request
        try {
            activity.startActivityForResult(intent, request.kind)
        } catch (_: ActivityNotFoundException) {
            request.finish(UNAVAILABLE)
        } catch (_: SecurityException) {
            request.finish(ACCESS_DENIED)
        } catch (_: RuntimeException) {
            request.finish(FAILED)
        }
    }

    fun result(context: Context, kind: Int, code: Int, data: Intent?) {
        val request = pending ?: return
        if (request.kind != kind || request.transferring) return
        if (code == Activity.RESULT_CANCELED) return request.finish(CANCELLED)
        if (code != Activity.RESULT_OK || data == null) return request.finish(FAILED)
        request.transferring = true
        val app = context.applicationContext
        Host.NETWORK.execute {
            val copies = mutableListOf<File>()
            val (status, files) = try {
                val selected = selection(data, request.multiple)
                val bytes = request.bytes
                if (bytes == null) {
                    OK to importFiles(app, selected, copies)
                } else {
                    val stream = app.contentResolver.openOutputStream(selected.single(), "wt")
                        ?: throw IOException()
                    stream.use { it.write(bytes) }
                    OK to null
                }
            } catch (_: TooLarge) {
                TOO_LARGE to null
            } catch (_: SecurityException) {
                ACCESS_DENIED to null
            } catch (_: Exception) {
                FAILED to null
            }
            if (status != OK) copies.forEach { it.delete() }
            main.post { request.finish(status, files) }
        }
    }

    private class TooLarge : IOException()

    private fun selection(data: Intent, multiple: Boolean): List<Uri> {
        val clip = data.clipData
        val urls = if (clip != null && clip.itemCount > 0) {
            if (clip.itemCount > MAX_FILES || (!multiple && clip.itemCount > 1)) throw TooLarge()
            List(clip.itemCount) { clip.getItemAt(it).uri ?: throw IOException() }
        } else {
            listOf(data.data ?: throw IOException())
        }
        if (urls.any { it.scheme != ContentResolver.SCHEME_CONTENT || it.authority.isNullOrEmpty() }) {
            throw SecurityException()
        }
        return urls
    }

    private fun importFiles(app: Context, urls: List<Uri>, copies: MutableList<File>): String {
        val resolver = app.contentResolver
        val files = JSONArray()
        var remaining = MAX_BYTES
        val buffer = ByteArray(32 * 1024)
        for (uri in urls) {
            val file = File.createTempFile("rnp-doc-", ".tmp", app.cacheDir)
            copies.add(file)
            val stream = resolver.openInputStream(uri) ?: throw IOException()
            stream.use { input ->
                file.outputStream().use { output ->
                    while (true) {
                        val count = input.read(buffer)
                        if (count == -1) break
                        if (count == 0) throw IOException()
                        if (count > remaining) throw TooLarge()
                        output.write(buffer, 0, count)
                        remaining -= count
                    }
                }
            }
            files.put(JSONObject().put("path", file.absolutePath).put("name", label(resolver, uri)))
        }
        return files.toString()
    }

    private fun label(resolver: ContentResolver, uri: Uri): String {
        val column = OpenableColumns.DISPLAY_NAME
        return try {
            resolver.query(uri, arrayOf(column), null, null, null)?.use { cursor ->
                val index = cursor.getColumnIndex(column)
                if (index >= 0 && cursor.moveToFirst()) cursor.getString(index) else null
            }?.takeIf { it.length <= 255 } ?: ""
        } catch (_: RuntimeException) {
            ""
        }
    }
}
