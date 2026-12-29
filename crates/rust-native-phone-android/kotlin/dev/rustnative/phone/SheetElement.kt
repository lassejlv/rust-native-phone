package dev.rustnative.phone

import android.graphics.Color
import android.os.Build
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.Window
import android.view.WindowInsets
import android.widget.LinearLayout
import androidx.core.graphics.Insets
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import com.google.android.material.bottomsheet.BottomSheetBehavior
import com.google.android.material.bottomsheet.BottomSheetDialog
import com.google.android.material.bottomsheet.BottomSheetDragHandleView
import org.json.JSONObject

internal abstract class Presentation(host: Host, id: Int) : Element(host, id) {
    override fun view(): View? = null
    abstract fun show()
}

/** A page in a Material bottom sheet. */
internal class SheetElement(host: Host, id: Int) : Presentation(host, id) {
    private val dialog = BottomSheetDialog(host.context()).also {
        drawBehindBars(checkNotNull(it.window))
    }
    private val page = PageView(dialog.context)
    private var medium = false
    private var custom: Int? = null
    private var expands = false
    private var expandedHeight: Int? = null
    private var keyboard = 0
    private var closed = false
    private val root = object : LinearLayout(dialog.context) {
        override fun dispatchApplyWindowInsets(insets: WindowInsets): WindowInsets {
            val all = WindowInsetsCompat.toWindowInsetsCompat(insets)
            val covered = all.getInsets(WindowInsetsCompat.Type.ime()).bottom
            val bars = all.getInsets(WindowInsetsCompat.Type.systemBars()).bottom
            keyboard = (covered - bars).coerceAtLeast(0)
            resize()
            val inner = WindowInsetsCompat.Builder(all)
                .setInsets(WindowInsetsCompat.Type.systemBars(), Insets.NONE)
                .setInsets(WindowInsetsCompat.Type.displayCutout(), Insets.NONE)
                .setInsets(WindowInsetsCompat.Type.ime(), Insets.of(0, 0, 0, keyboard))
                .build()
                .toWindowInsets()
            page.dispatchApplyWindowInsets(checkNotNull(inner))
            return insets
        }
    }

    init {
        page.hasHandle = true
        root.orientation = LinearLayout.VERTICAL
        root.addView(BottomSheetDragHandleView(dialog.context))
        root.addView(page, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
        dialog.setContentView(root, ViewGroup.LayoutParams(MATCH_PARENT, height(null)))
        dialog.behavior.skipCollapsed = true
        dialog.behavior.addBottomSheetCallback(object : BottomSheetBehavior.BottomSheetCallback() {
            override fun onStateChanged(bottomSheet: View, newState: Int) = resize()

            override fun onSlide(bottomSheet: View, slideOffset: Float) {
                if (expands) {
                    val clipped = (root.height - dialog.behavior.peekHeight).coerceAtLeast(0)
                    root.setPadding(0, 0, 0, (clipped * (1 - slideOffset.coerceIn(0f, 1f))).toInt())
                }
            }
        })
        dialog.setOnCancelListener { Native.send(id, Native.DISMISS) }
    }

    private fun height(custom: Int?): Int {
        val screen = host.context().resources.displayMetrics.heightPixels
        val large = screen - Palette.dp(host.context(), 24)
        val requested = custom ?: large
        return minOf(large, requested + keyboard)
    }

    private fun resize() {
        val params = root.layoutParams ?: return
        val opening = height(if (medium) host.context().resources.displayMetrics.heightPixels / 2 else custom)
        val height = if (expands) height(expandedHeight) else opening
        val behavior = dialog.behavior
        behavior.skipCollapsed = !expands
        if (expands) behavior.peekHeight = opening
        if (!expands || behavior.state == BottomSheetBehavior.STATE_EXPANDED) {
            root.setPadding(0, 0, 0, 0)
        } else if (behavior.state == BottomSheetBehavior.STATE_COLLAPSED) {
            root.setPadding(0, 0, 0, height - opening)
        }
        if (params.height != height) {
            params.height = height
            root.layoutParams = params
        }
    }

    /** Open the sheet, or open it again if the app wants it to stay after the user closed it. */
    override fun show() {
        if (!closed && !dialog.isShowing) {
            dialog.behavior.state = if (expands) BottomSheetBehavior.STATE_COLLAPSED else BottomSheetBehavior.STATE_EXPANDED
            dialog.show()
        }
    }

    override fun apply(props: JSONObject) {
        medium = props.optString("detent") == "medium"
        custom = props.optJSONObject("detent")?.let {
            Palette.dp(host.context(), it.getInt("height").coerceAtLeast(1))
        }
        expands = !props.isNull("expanded")
        expandedHeight = props.optJSONObject("expanded")?.let {
            Palette.dp(host.context(), it.getInt("height"))
        }
        if (!expands) dialog.behavior.state = BottomSheetBehavior.STATE_EXPANDED
        resize()
    }

    override fun setChildren(children: List<Element>) {
        page.setChildren(children)
        page.setBackgroundColor(Color.TRANSPARENT)
    }

    override fun close() {
        closed = true
        dialog.setOnCancelListener(null)
        dialog.dismiss()
    }

    private companion object {
        /** Let the sheet's color reach the bottom of the screen. */
        @Suppress("DEPRECATION")
        fun drawBehindBars(window: Window) {
            WindowCompat.setDecorFitsSystemWindows(window, false)
            window.navigationBarColor = Color.TRANSPARENT
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                window.isNavigationBarContrastEnforced = false
            }
        }
    }
}
