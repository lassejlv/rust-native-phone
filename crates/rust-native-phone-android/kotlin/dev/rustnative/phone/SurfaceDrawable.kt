package dev.rustnative.phone

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.drawable.GradientDrawable
import android.view.View
import org.json.JSONObject
import kotlin.math.roundToInt

internal class SurfaceDrawable(
    context: Context,
    props: JSONObject,
    decoration: JSONObject,
    radius: Float,
) : GradientDrawable() {
    private val density = context.resources.displayMetrics.density
    private val corners = decoration.optJSONArray("corners")
    private val radii = FloatArray(8) {
        if (corners == null) radius else corners.getDouble(it / 2).toFloat() * density
    }
    private val outlinePath = Path()
    private val shadow = decoration.optJSONObject("shadow")?.let {
        val color = Palette.color(context, it.getString("color"))
        val offset = it.getJSONArray("offset")
        val strength = (Color.alpha(color) * it.getDouble("opacity")).roundToInt()
        Paint(Paint.ANTI_ALIAS_FLAG).apply {
            setShadowLayer(
                (density * it.getDouble("radius").toFloat()).coerceAtLeast(0.01f),
                density * offset.getDouble(0).toFloat(),
                density * offset.getDouble(1).toFloat(),
                (color and 0x00ffffff) or (strength shl 24),
            )
        }
    }

    init {
        cornerRadii = radii
        val gradient = decoration.optJSONObject("gradient")
        if (gradient != null) {
            val axis = gradient.keys().next()
            orientation = when (axis) {
                "horizontal" -> Orientation.LEFT_RIGHT
                "vertical" -> Orientation.TOP_BOTTOM
                else -> Orientation.TL_BR
            }
            val stops = gradient.getJSONArray(axis)
            colors = IntArray(2) { Palette.color(context, stops.getString(it)) }
        } else if (!props.isNull("background")) {
            setColor(Palette.color(context, props.getString("background")))
        }
        decoration.optJSONArray("border")?.let {
            val width = it.getDouble(1)
            if (width > 0.0) {
                setStroke(Palette.dp(context, width).coerceAtLeast(1), Palette.color(context, it.getString(0)))
            }
        }
    }

    fun drawShadow(canvas: Canvas, view: View) {
        val paint = shadow ?: return
        if (view.alpha <= 0f) return
        outlinePath.rewind()
        outlinePath.addRoundRect(
            RectF(view.x, view.y, view.x + view.width, view.y + view.height),
            radii,
            Path.Direction.CW,
        )
        paint.alpha = (view.alpha * 255).roundToInt()
        val state = canvas.save()
        canvas.clipOutPath(outlinePath)
        canvas.drawPath(outlinePath, paint)
        canvas.restoreToCount(state)
    }
}
