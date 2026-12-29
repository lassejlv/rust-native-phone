package dev.rustnative.phone

import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import org.json.JSONObject

/** The native side of one element in the Rust view tree. */
internal abstract class Element(val host: Host, val id: Int) {
    /**
     * How the element takes spare space. `page` and `spacer` grow both ways, `fill`
     * and `flexible` only sideways, and `fixed` not at all.
     */
    var growth = "fixed"

    /** In pixels, or `WRAP_CONTENT`. */
    var width = WRAP_CONTENT
    private var widthWeight = 0.0
    var height = WRAP_CONTENT
    var layer: JSONObject? = null
    var aboveSheet = false

    /** The view to put in the parent, or null if the parent draws this element itself. */
    abstract fun view(): View?

    open fun pressTarget(): View? = view()
    open fun accessibilityTarget(): View? = pressTarget()
    var accessibility: Accessibility? = null
    private var motion: MotionDriver? = null

    fun applyMotion(settings: JSONObject?) {
        val view = view() ?: return
        if (settings == null) {
            if (motion == null) return
            motion?.close(reset = true)
            motion = null
        } else {
            val driver = motion ?: MotionDriver(id, view).also { motion = it }
            driver.apply(settings, pressTarget())
        }
        (view.layoutParams as? StackLayout.Params)?.motion = motion
    }

    fun stopMotion() = motion?.close()

    /** Change only what differs from [props]. */
    abstract fun apply(props: JSONObject)

    open fun setChildren(children: List<Element>) {}

    /** The element is no longer described. */
    open fun close() {}

    open fun focus() {}

    /** Apply the settings every element has. */
    fun applyCommon(common: JSONObject) {
        val view = view() ?: return
        view.alpha = common.optDouble("opacity", 1.0).toFloat()
        width = size(common, "width")
        widthWeight = common.optDouble("width_weight", 0.0)
        height = size(common, "height")
        layer = common.optJSONObject("layer")
        aboveSheet = common.optBoolean("above_sheet")
        (view.parent as? StackLayout)?.let(::placeIn)
    }

    private fun size(common: JSONObject, side: String): Int {
        if (common.isNull(side)) return WRAP_CONTENT
        return Palette.dp(host.context(), common.getDouble(side))
    }

    fun placeIn(stack: StackLayout) {
        val params = checkNotNull(view()).layoutParams as StackLayout.Params
        params.growth = growth
        params.motion = motion
        params.fixedWidth = width
        params.widthWeight = widthWeight
        params.fixedHeight = height
        stack.requestLayout()
    }

    companion object {
        fun detach(view: View) {
            (view.parent as? ViewGroup)?.removeView(view)
        }
    }
}
