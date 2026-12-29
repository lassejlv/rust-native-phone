package dev.rustnative.phone

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.view.View
import org.json.JSONObject
import kotlin.math.roundToInt

internal class SurfaceDrawable(
    owner: View,
    props: JSONObject,
    decoration: JSONObject,
    radius: Float,
) : GradientDrawable() {
    private val context = owner.context
    private val density = context.resources.displayMetrics.density
    private val corners = decoration.optJSONArray("corners")
    private val radii = FloatArray(8) {
        if (corners == null) radius else corners.getDouble(it / 2).toFloat() * density
    }
    private val outlinePath = Path()
    private val material = if (decoration.isNull("backdrop_blur")) null else decoration.getString("backdrop_blur")
    private val inset = decoration.optJSONArray("border")?.let {
        if (it.getDouble(1) > 0.0) Palette.dp(context, it.getDouble(1)).coerceAtLeast(1) else 0
    } ?: 0
    private val materialPath = Path()
    private val surfaceColor = Palette.color(context, "surface")
    private val backdrop: BackdropBlur?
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
            setStroke(inset, Palette.color(context, it.getString(0)))
        }
        backdrop = if (Build.VERSION.SDK_INT >= 31 && material != null) {
            BackdropBlur(owner, material, ::drawBase)
        } else null
    }

    private fun drawBase(canvas: Canvas) {
        super.draw(canvas)
    }

    override fun draw(canvas: Canvas) {
        super.draw(canvas)
        if (material == null) return
        val area = RectF(bounds)
        area.inset(inset.toFloat(), inset.toFloat())
        if (area.isEmpty) return
        materialPath.rewind()
        materialPath.addRoundRect(area, radii, Path.Direction.CW)
        val state = canvas.save()
        canvas.clipPath(materialPath)
        if (Build.VERSION.SDK_INT >= 31 && backdrop != null && canvas.isHardwareAccelerated) {
            backdrop.draw(canvas, surfaceColor)
        } else {
            canvas.drawColor(surfaceColor)
        }
        canvas.restoreToCount(state)
    }

    fun close() {
        if (Build.VERSION.SDK_INT >= 31) backdrop?.close()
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
