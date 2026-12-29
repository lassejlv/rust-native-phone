package dev.rustnative.phone

import android.view.View

/** A channel from a custom Android view to its current Rust handler. */
internal class NativeEvents(private val id: Int) : View.OnClickListener {
    override fun onClick(view: View) = send("click")

    fun send(value: String) {
        Native.input(id, Native.NATIVE_EVENT, Native.TEXT, 0.0, value)
    }
}
