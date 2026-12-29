package dev.rustnative.phone

import android.Manifest
import android.app.Activity
import android.content.pm.PackageManager
import android.nfc.NdefMessage
import android.nfc.NdefRecord
import android.nfc.NfcAdapter
import android.nfc.Tag
import android.nfc.tech.Ndef
import android.os.Handler
import android.os.Looper
import java.util.concurrent.atomic.AtomicBoolean
import org.json.JSONArray
import org.json.JSONObject

internal class NdefReader(private val activity: Activity) {
    private class Session(val token: Int, val adapter: NfcAdapter, val message: NdefMessage?) {
        val claimed = AtomicBoolean()
        @Volatile var cancelled = false
        @Volatile var tag: Ndef? = null
    }

    private val main = Handler(Looper.getMainLooper())
    private var current: Session? = null

    fun begin(token: Int, records: JSONArray?) {
        if (current != null) return radioError(token, "Busy")
        if (activity.checkSelfPermission(Manifest.permission.NFC) != PackageManager.PERMISSION_GRANTED) {
            return radioError(token, "Unavailable")
        }
        try {
            val adapter = NfcAdapter.getDefaultAdapter(activity) ?: return radioError(token, "Unavailable")
            if (!adapter.isEnabled) return radioError(token, "Disabled")
            val message = records?.let {
                NdefMessage(Array(it.length()) { index ->
                    val r = it.getJSONObject(index)
                    NdefRecord(
                        r.getInt("tnf").toShort(), r.getJSONArray("kind").bytes(),
                        r.getJSONArray("id").bytes(), r.getJSONArray("payload").bytes(),
                    )
                })
            }
            val session = Session(token, adapter, message)
            current = session
            val flags = NfcAdapter.FLAG_READER_NFC_A or NfcAdapter.FLAG_READER_NFC_B or
                NfcAdapter.FLAG_READER_NFC_F or NfcAdapter.FLAG_READER_NFC_V
            adapter.enableReaderMode(activity, { tag ->
                if (!session.cancelled && session.claimed.compareAndSet(false, true)) {
                    Host.NETWORK.execute { exchange(session, tag) }
                }
            }, flags, null)
            main.postDelayed({ finish(session, null, "Timeout") }, 60_000)
        } catch (e: RuntimeException) {
            val error = when (e) {
                is SecurityException -> "Denied"
                is IllegalArgumentException -> "Invalid"
                else -> "Unavailable"
            }
            current?.let { finish(it, null, error) } ?: radioError(token, error)
        }
    }

    private fun exchange(session: Session, tag: Tag) {
        var result: Any? = null
        var error = "Failed"
        try {
            val ndef = Ndef.get(tag)
            if (ndef == null) {
                error = "Unsupported"
            } else {
                session.tag = ndef
                ndef.use {
                    if (session.cancelled) return
                    it.connect()
                    val message = session.message
                    if (session.cancelled) return
                    when {
                        message == null -> {
                            val records = it.ndefMessage?.records ?: emptyArray()
                            result = JSONObject().put("Ndef", JSONArray().apply {
                                for (record in records) {
                                    put(JSONObject().put("tnf", record.tnf.toInt())
                                        .put("kind", radioBytes(record.type))
                                        .put("id", radioBytes(record.id))
                                        .put("payload", radioBytes(record.payload)))
                                }
                            })
                        }
                        !it.isWritable -> error = "Unsupported"
                        message.byteArrayLength > it.maxSize -> error = "TooLarge"
                        !session.cancelled -> {
                            it.writeNdefMessage(message)
                            result = "Done"
                        }
                    }
                }
            }
        } catch (_: SecurityException) {
            error = "Denied"
        } catch (_: Exception) {
            error = "Failed"
        } finally {
            session.tag = null
        }
        main.post { finish(session, result, error) }
    }

    fun cancel() {
        current?.let { finish(it, null, "Cancelled") }
    }

    private fun finish(session: Session, result: Any?, error: String) {
        if (current !== session) return
        current = null
        session.cancelled = true
        main.removeCallbacksAndMessages(null)
        runCatching { session.adapter.disableReaderMode(activity) }
        session.tag?.let { tag -> Host.NETWORK.execute { runCatching { tag.close() } } }
        if (result != null) radioSuccess(session.token, result) else radioError(session.token, error)
    }
}
