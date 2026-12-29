package dev.rustnative.phone

import android.view.View
import java.util.function.IntConsumer

/** Calls into Rust. Keep these static methods in sync with src/exports.rs. */
internal object Native {
    const val PRESS = 0
    const val CHANGE = 1
    const val SUBMIT = 2
    const val DISMISS = 3
    const val BACK = 4
    const val REFRESH = 5
    const val LONG_PRESS = 6
    const val SWIPE = 16
    const val NATIVE_EVENT = 32
    const val TEXT_LINK = 48
    const val MENU = 56
    const val ACCESSIBILITY_ACTION = 100

    const val NONE = 0
    const val TEXT = 1
    const val BOOL = 2
    const val NUMBER = 3
    const val INDEX = 4
    const val DATE = 5
    const val TIME = 56
    const val DATE_TIME = 57

    const val DONE = 0
    const val CANCELLED = 1
    const val PICKED = 2
    const val READ = 3
    const val FLAG = 4
    const val PHOTO = 5
    const val BROWSER_SIGN_IN = 64
    const val GOOGLE_SIGN_IN = 65
    const val SOCKET_OPEN = 110
    const val SOCKET_TEXT = 111
    const val SOCKET_CLOSED = 112
    const val SOCKET_FAILED = 113
    const val AUTHENTICATION_AVAILABILITY = 130
    const val AUTHENTICATION = 131
    const val RADIO = 160
    const val STORE = 170
    const val PURCHASE_UPDATE = 171

    init {
        System.loadLibrary("app")
    }

    @JvmStatic external fun start(host: Host)
    @JvmStatic external fun input(id: Int, slot: Int, type: Int, number: Double, text: String?)
    @JvmStatic external fun mount(id: Int)
    @JvmStatic external fun motionExit(id: Int): Boolean
    @JvmStatic external fun motionFrame(
        id: Int, seconds: Double, down: Boolean, reduced: Boolean,
        layout: Boolean, values: DoubleArray,
    ): Boolean
    @JvmStatic external fun reply(token: Int, kind: Int, index: Int, text: String?)
    @JvmStatic external fun response(token: Int, status: Int, headers: Array<String>, body: ByteArray, error: String?)
    @JvmStatic external fun chunk(token: Int, bytes: ByteArray)
    @JvmStatic external fun lifecycle(foreground: Boolean)
    @JvmStatic external fun window(
        screenWidth: Float, screenHeight: Float, width: Float, height: Float,
        top: Float, start: Float, bottom: Float, end: Float,
    )
    @JvmStatic external fun position(token: Int, watch: Boolean, status: Int, latitude: Double, longitude: Double, accuracy: Double)
    @JvmStatic external fun link(link: String)
    @JvmStatic external fun notificationPermission(token: Int, status: String)
    @JvmStatic external fun push(kind: String, value: String)
    @JvmStatic external fun wake()
    @JvmStatic external fun socketBytes(token: Int, bytes: ByteArray)
    @JvmStatic external fun startJob(folder: String, done: IntConsumer): Boolean
    @JvmStatic external fun stopJob()
    @JvmStatic external fun jobResult(result: Int)

    fun hold(view: View, id: Int, enabled: Boolean) {
        val listener = if (enabled) {
            View.OnLongClickListener {
                send(id, LONG_PRESS)
                true
            }
        } else null
        view.setOnLongClickListener(listener)
        view.isLongClickable = enabled
    }

    fun send(id: Int, slot: Int) {
        input(id, slot, NONE, 0.0, null)
    }
}
