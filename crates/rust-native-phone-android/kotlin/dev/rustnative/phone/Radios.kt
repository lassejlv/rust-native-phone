package dev.rustnative.phone

import android.app.Activity
import android.content.pm.PackageManager
import org.json.JSONArray
import org.json.JSONObject

internal fun radioBytes(value: ByteArray) = JSONArray().apply {
    value.forEach { put(it.toInt() and 255) }
}

internal fun JSONArray.bytes() = ByteArray(length()) { getInt(it).toByte() }

internal fun radioReply(token: Int, answer: JSONObject) {
    Native.reply(token, Native.RADIO, 0, answer.toString())
}

internal fun radioError(token: Int, error: String) = radioReply(token, JSONObject().put("Err", error))
internal fun radioSuccess(token: Int, value: Any) = radioReply(token, JSONObject().put("Ok", value))

internal class Radios(private val activity: Activity) {
    private val ble = BluetoothCentral(activity)
    private val ndef = NdefReader(activity)
    private var resumed = false

    fun resume() {
        resumed = true
        ble.resume()
    }

    fun pause() {
        resumed = false
        ndef.cancel()
    }

    fun stop() {
        pause()
        ble.close("Cancelled")
    }

    fun permission(code: Int, results: IntArray) {
        if (code == BluetoothCentral.PERMISSION) {
            ble.decided(resumed, results.isNotEmpty() && results.all { it == PackageManager.PERMISSION_GRANTED })
        }
    }

    fun perform(token: Int, request: JSONObject) {
        when (val op = request.getString("op")) {
            "CancelNdef" -> ndef.cancel()
            "CloseBle" -> ble.close("Cancelled")
            else -> when {
                !resumed -> radioError(token, "Cancelled")
                op == "ReadNdef" || op == "WriteNdef" -> ndef.begin(token, request.optJSONArray("records"))
                else -> ble.perform(token, op, request)
            }
        }
    }
}
