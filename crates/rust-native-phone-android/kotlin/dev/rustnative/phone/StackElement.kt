package dev.rustnative.phone

import android.graphics.Outline
import android.graphics.drawable.GradientDrawable
import android.view.View
import android.view.ViewOutlineProvider
import org.json.JSONObject

/** A column or row. */
internal class StackElement(host: Host, id: Int, horizontal: Boolean) : Element(host, id) {
    private val stack = StackLayout(host.context(), horizontal)

    override fun view() = stack

    override fun apply(props: JSONObject) {
        applyStack(stack, props)
        applySurface(id, stack, props)
        stack.applyGestures(id, stack, props)
    }

    override fun setChildren(children: List<Element>) {
        growth = if (children.any { it.growth != "fixed" }) "flexible" else "fixed"
        arrange(stack, children)
        (stack.parent as? StackLayout)?.let(::placeIn)
    }

    companion object {
        fun applyStack(stack: StackLayout, props: JSONObject) {
            val padding = props.getJSONObject("padding")
            val context = stack.context
            stack.spacing = Palette.dp(context, props.getDouble("spacing"))
            stack.align = props.getString("align")
            stack.setPaddingRelative(
                Palette.dp(context, padding.getDouble("start")),
                Palette.dp(context, padding.getDouble("top")),
                Palette.dp(context, padding.getDouble("end")),
                Palette.dp(context, padding.getDouble("bottom")),
            )
            stack.requestLayout()
        }

        fun applySurface(id: Int, view: View, props: JSONObject) {
            val radius = Palette.dp(view.context, props.getDouble("radius")).toFloat()
            val decoration = props.optJSONObject("decoration")
            (view.background as? SurfaceDrawable)?.close()
            view.background = if (decoration != null) {
                SurfaceDrawable(view, props, decoration, radius)
            } else if (props.isNull("background")) {
                null
            } else {
                GradientDrawable().apply {
                    setColor(Palette.color(view.context, props.getString("background")))
                    cornerRadius = radius
                }
            }
            clip(view, if (decoration == null) radius else 0f)
            val tappable = props.getBoolean("tappable")
            val holdable = props.getBoolean("holdable")
            val menu = props.getJSONArray("menu")
            view.foreground = if (tappable || holdable || menu.length() > 0) Palette.ripple(view) else null
            view.setOnClickListener(
                if (tappable) View.OnClickListener { Native.send(id, Native.PRESS) } else null
            )
            view.isClickable = tappable
            Menus.context(view, id, holdable, menu)
        }

        fun clip(view: View, pixels: Float) {
            view.outlineProvider = object : ViewOutlineProvider() {
                override fun getOutline(clipped: View, outline: Outline) {
                    outline.setRoundRect(0, 0, clipped.width, clipped.height, pixels)
                }
            }
            view.clipToOutline = pixels > 0f
        }

        /** Show exactly these children in order, touching only what differs. */
        fun arrange(stack: StackLayout, children: List<Element>) {
            for (i in stack.childCount - 1 downTo 0) {
                val old = stack.getChildAt(i)
                if (children.none { it.view() === old }) {
                    val motion = (old.layoutParams as? StackLayout.Params)?.motion
                    if (motion?.exit() != true) stack.removeViewAt(i)
                }
            }
            children.forEachIndexed { i, child ->
                val view = checkNotNull(child.view())
                if (stack.getChildAt(i) !== view) {
                    Element.detach(view)
                    stack.addView(view, i)
                }
                child.placeIn(stack)
            }
        }
    }
}
