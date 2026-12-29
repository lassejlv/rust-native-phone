package dev.rustnative.phone

import android.graphics.Canvas
import android.graphics.Rect
import android.graphics.RenderEffect
import android.graphics.RenderNode
import android.graphics.Shader
import android.view.View
import android.view.ViewGroup
import android.view.ViewTreeObserver
import androidx.annotation.RequiresApi

/** Record only the layers behind the panel. Its children stay in the ordinary view hierarchy. */
@RequiresApi(31)
internal class BackdropBlur(
    private val owner: View,
    style: String,
    private val drawBase: (Canvas) -> Unit,
) : ViewTreeObserver.OnPreDrawListener, View.OnAttachStateChangeListener {
    private val node = RenderNode("Panel backdrop")
    private val visible = Rect()
    private val origin = IntArray(2)
    private val location = IntArray(2)
    private val tint: Int

    init {
        val (radius, alpha) = when (style) {
            "thin" -> 8f to 0x50
            "thick" -> 24f to 0xcd
            else -> 16f to 0x90
        }
        tint = alpha shl 24
        val pixels = radius * owner.resources.displayMetrics.density
        node.setRenderEffect(RenderEffect.createBlurEffect(pixels, pixels, Shader.TileMode.CLAMP))
        owner.addOnAttachStateChangeListener(this)
        if (owner.isAttachedToWindow) onViewAttachedToWindow(owner)
    }

    override fun onViewAttachedToWindow(view: View) {
        view.viewTreeObserver.addOnPreDrawListener(this)
    }

    override fun onViewDetachedFromWindow(view: View) {
        val observer = view.viewTreeObserver
        if (observer.isAlive) observer.removeOnPreDrawListener(this)
        node.discardDisplayList()
    }

    fun close() {
        owner.removeOnAttachStateChangeListener(this)
        if (owner.isAttachedToWindow) onViewDetachedFromWindow(owner)
    }

    override fun onPreDraw(): Boolean {
        val width = owner.width
        val height = owner.height
        if (width <= 0 || height <= 0 || !owner.isShown || !owner.isHardwareAccelerated) return true
        if (!owner.getLocalVisibleRect(visible)) return true
        val first = !node.hasDisplayList()
        owner.getLocationInWindow(origin)
        node.setPosition(0, 0, width, height)
        val recording = node.beginRecording(width, height)
        try {
            behind(recording, owner)
            owner.background?.setBounds(0, 0, width, height)
            drawBase(recording)
        } finally {
            node.endRecording()
        }
        if (first) owner.invalidate()
        return true
    }

    private fun behind(canvas: Canvas, panel: View) {
        val parent = panel.parent as? ViewGroup ?: return
        behind(canvas, parent)
        parent.background?.let { background ->
            positioned(canvas, parent) {
                if (background.bounds.isEmpty) background.setBounds(0, 0, parent.width, parent.height)
                background.draw(canvas)
            }
        }
        for (index in 0 until parent.indexOfChild(panel)) {
            val sibling = parent.getChildAt(index)
            if (sibling.visibility != View.VISIBLE || sibling.alpha <= 0f) continue
            positioned(canvas, sibling) {
                if (sibling.alpha < 1f) {
                    canvas.saveLayerAlpha(
                        0f, 0f, sibling.width.toFloat(), sibling.height.toFloat(), (255 * sibling.alpha).toInt()
                    )
                }
                sibling.draw(canvas)
            }
        }
    }

    private inline fun positioned(canvas: Canvas, view: View, draw: () -> Unit) {
        view.getLocationInWindow(location)
        val x = (location[0] - origin[0]).toFloat()
        val y = (location[1] - origin[1]).toFloat()
        if (canvas.quickReject(x, y, x + view.width, y + view.height)) return
        val state = canvas.save()
        canvas.translate(x, y)
        draw()
        canvas.restoreToCount(state)
    }

    fun draw(canvas: Canvas, surface: Int) {
        if (node.hasDisplayList()) {
            canvas.drawRenderNode(node)
            canvas.drawColor((surface and 0x00ffffff) or tint)
        } else {
            canvas.drawColor(surface)
        }
    }
}
