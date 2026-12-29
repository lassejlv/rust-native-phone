package dev.rustnative.phone

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.Shader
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
    private val clip = decoration.optBoolean("clip")
    private val surfacePath = Path()
    private val gradientPaint = decoration.optJSONArray("linear_gradient")?.let { gradient ->
        val stops = gradient.getJSONArray(1)
        val colors = IntArray(stops.length()) {
            val stop = stops.getJSONObject(it)
            val color = Palette.color(context, stop.getString("color"))
            val alpha = (Color.alpha(color) * stop.getDouble("alpha")).roundToInt()
            (color and 0x00ffffff) or (alpha shl 24)
        }
        val locations = FloatArray(stops.length()) {
            stops.getJSONObject(it).getDouble("position").toFloat()
        }
        val direction = gradient.getString(0)
        val paint = Paint(Paint.ANTI_ALIAS_FLAG)
        return@let { area: Rect ->
            val x = if (direction == "vertical") area.left else area.right
            val y = if (direction == "horizontal") area.top else area.bottom
            paint.shader = LinearGradient(
                area.left.toFloat(), area.top.toFloat(), x.toFloat(), y.toFloat(),
                colors, locations, Shader.TileMode.CLAMP,
            )
            paint
        }
    }
    private var fill: Paint? = null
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
        if (gradientPaint != null) {
            setColor(Color.TRANSPARENT)
        } else if (gradient != null) {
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

    override fun onBoundsChange(bounds: Rect) {
        super.onBoundsChange(bounds)
        surfacePath.rewind()
        surfacePath.addRoundRect(RectF(bounds), radii, Path.Direction.CW)
        fill = if (bounds.isEmpty) null else gradientPaint?.invoke(bounds)
    }

    fun clipContents(canvas: Canvas, view: View) {
        if (!clip) return
        val x = view.scrollX.toFloat()
        val y = view.scrollY.toFloat()
        canvas.translate(x, y)
        canvas.clipPath(surfacePath)
        canvas.translate(-x, -y)
    }

    private fun drawBase(canvas: Canvas) {
        fill?.let { canvas.drawPath(surfacePath, it) }
        super.draw(canvas)
    }

    override fun draw(canvas: Canvas) {
        drawBase(canvas)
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
