package dev.rustnative.phone

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.ImageDecoder
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.provider.MediaStore
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.FileProvider
import java.io.File
import java.io.IOException
import java.util.UUID
import kotlin.math.roundToInt

/**
 * Photos from the user's library and camera. They become JPEG files without the place they were
 * taken, so an app doesn't share more than the user expects.
 */
internal object Photos {
    private const val PICK = 0x5250
    private const val TAKE = 0x5251

    /** The longest side of a photo in pixels. */
    private const val LONGEST = 4096
    private const val QUALITY = 90

    /** Reasons that Rust knows by number. */
    private const val FOUND = 0
    private const val CANCELLED = 1
    private const val NOT_ALLOWED = 2
    private const val NO_CAMERA = 3
    private const val FAILED = 4

    private val MAIN = Handler(Looper.getMainLooper())

    /** Who waits for a photo. This outlives the activity, which Android may remake meanwhile. */
    private var waiting: Int? = null

    /** Where the camera puts its photo. */
    private var taken: File? = null

    fun pick(activity: AppCompatActivity, token: Int) {
        val images = PickVisualMediaRequest(PickVisualMedia.ImageOnly)
        expect(token)
        open(activity, PickVisualMedia().createIntent(activity, images), PICK)
    }

    fun take(activity: AppCompatActivity, token: Int) {
        expect(token)
        val file = File(folder(activity, "camera"), "${UUID.randomUUID()}.jpg")
        taken = file
        val target = FileProvider.getUriForFile(activity, "${activity.packageName}.rnp.camera", file)
        val camera = Intent(MediaStore.ACTION_IMAGE_CAPTURE).apply {
            putExtra(MediaStore.EXTRA_OUTPUT, target)
            clipData = ClipData.newRawUri(null, target)
            addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION or Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        open(activity, camera, TAKE)
    }

    private fun expect(token: Int) {
        answer(stopWaiting(), CANCELLED, null)
        waiting = token
    }

    private fun stopWaiting(): Int? = waiting.also { waiting = null }

    /** The newer way loses the answer when Android remakes the activity. */
    @Suppress("DEPRECATION")
    private fun open(activity: AppCompatActivity, intent: Intent, request: Int) {
        try {
            activity.startActivityForResult(intent, request)
        } catch (_: ActivityNotFoundException) {
            answer(stopWaiting(), if (request == TAKE) NO_CAMERA else FAILED, "no app can show photos")
        } catch (_: SecurityException) {
            answer(stopWaiting(), NOT_ALLOWED, null)
        }
    }

    fun result(context: Context, request: Int, code: Int, data: Intent?) {
        if (request != PICK && request != TAKE) return

        val token = stopWaiting()
        val app = context.applicationContext
        val original = if (request == TAKE) taken else null
        val photo = when {
            request == PICK -> PickVisualMedia().parseResult(code, data)
            code == Activity.RESULT_OK && original != null -> Uri.fromFile(original)
            else -> null
        }
        if (photo == null) {
            delete(original)
            answer(token, CANCELLED, null)
            return
        }
        Host.NETWORK.execute {
            val (reason, text) = try {
                FOUND to save(app, photo).path
            } catch (failure: IOException) {
                FAILED to failure.toString()
            } catch (failure: RuntimeException) {
                FAILED to failure.toString()
            }
            delete(original)
            MAIN.post { answer(token, reason, text) }
        }
    }

    private fun delete(file: File?) {
        file?.delete()
    }

    private fun answer(token: Int?, reason: Int, text: String?) {
        if (token != null) Native.reply(token, Native.PHOTO, reason, text)
    }

    private fun save(context: Context, photo: Uri): File {
        val source = ImageDecoder.createSource(context.contentResolver, photo)
        val picture = ImageDecoder.decodeBitmap(source) { decoder, info, _ ->
            val across = info.size.width
            val down = info.size.height
            val shrink = minOf(1.0, LONGEST.toDouble() / maxOf(across, down))
            decoder.setTargetSize(
                (across * shrink).roundToInt().coerceAtLeast(1),
                (down * shrink).roundToInt().coerceAtLeast(1),
            )
            decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
        }
        val file = File(folder(context, "photos"), "${UUID.randomUUID()}.jpg")
        try {
            file.outputStream().use { picture.compress(Bitmap.CompressFormat.JPEG, QUALITY, it) }
        } finally {
            picture.recycle()
        }
        return file
    }

    /** A folder that Android empties when it needs the space. */
    private fun folder(context: Context, name: String): File =
        File(context.cacheDir, name).apply { mkdirs() }
}
