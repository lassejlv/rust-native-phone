package dev.rustnative.phone

import android.content.Context
import android.graphics.Canvas
import android.graphics.DashPathEffect
import android.graphics.Paint
import android.graphics.Path
import android.view.View
import org.json.JSONArray
import org.json.JSONObject

internal class DrawingElement(host: Host, id: Int) : ControlElement(host, id, "flexible") {
    private val drawing = DrawingView(host.context())

    override fun view(): View = drawing

    override fun apply(props: JSONObject) {
        drawing.shapes = props.getJSONArray("shapes")
        drawing.invalidate()
    }

    private class DrawingView(context: Context) : View(context) {
        private val density = resources.displayMetrics.density
        private val path = Path()
        private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
        var shapes = JSONArray()

        override fun onDraw(canvas: Canvas) {
            for (i in 0 until shapes.length()) {
                val shape = shapes.getJSONObject(i)
                trace(shape.getJSONArray("path"))
                paint.pathEffect = null
                if (!shape.isNull("fill")) {
                    paint.style = Paint.Style.FILL
                    paint.color = Palette.color(context, shape.getString("fill"))
                    canvas.drawPath(path, paint)
                }
                shape.optJSONArray("stroke")?.let { stroke ->
                    paint.style = Paint.Style.STROKE
                    paint.color = Palette.color(context, stroke.getString(0))
                    paint.strokeWidth = density * stroke.getDouble(1).toFloat()
                    shape.optJSONArray("dash")?.let { dash ->
                        val lengths = FloatArray(2) { density * dash.getDouble(it).toFloat() }
                        paint.pathEffect = DashPathEffect(lengths, 0f)
                    }
                    canvas.drawPath(path, paint)
                }
            }
        }

        private fun trace(segments: JSONArray) {
            path.rewind()
            for (i in 0 until segments.length()) {
                if (segments.get(i) == "close") {
                    path.close()
                    continue
                }
                val segment = segments.getJSONObject(i)
                val type = segment.keys().next()
                val args = segment.getJSONArray(type)
                fun x(index: Int) = args.getDouble(index).toFloat() * width
                fun y(index: Int) = args.getDouble(index).toFloat() * height
                when (type) {
                    "move" -> path.moveTo(x(0), y(1))
                    "line" -> path.lineTo(x(0), y(1))
                    "quad" -> path.quadTo(x(0), y(1), x(2), y(3))
                    "circle" -> path.addCircle(x(0), y(1), args.getDouble(2).toFloat() * density, Path.Direction.CW)
                    "rect" -> path.addRect(x(0), y(1), x(2), y(3), Path.Direction.CW)
                }
            }
        }
    }
}
