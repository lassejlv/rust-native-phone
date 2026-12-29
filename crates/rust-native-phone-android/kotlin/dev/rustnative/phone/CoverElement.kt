package dev.rustnative.phone

import android.app.Dialog
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import androidx.core.view.WindowCompat
import com.google.android.material.R
import org.json.JSONObject

/** A separate full window closed only by app state, not by Back or a drag. */
internal class CoverElement(host: Host, id: Int) : Presentation(host, id) {
    private val dialog = Dialog(host.context(), R.style.Theme_Material3_DayNight_NoActionBar)
    private val page = PageView(host.context())

    init {
        dialog.setCancelable(false)
        dialog.setCanceledOnTouchOutside(false)
        val window = checkNotNull(dialog.window)
        WindowCompat.setDecorFitsSystemWindows(window, false)
        dialog.setContentView(page)
        window.setLayout(MATCH_PARENT, MATCH_PARENT)
    }

    override fun apply(props: JSONObject) {}

    override fun setChildren(children: List<Element>) = page.setChildren(children)

    override fun show() {
        if (!dialog.isShowing) dialog.show()
    }

    override fun close() = dialog.dismiss()
}
