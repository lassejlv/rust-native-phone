package dev.rustnative.phone

import android.content.Context
import android.graphics.Typeface
import android.text.SpannableString
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.TextPaint
import android.text.method.LinkMovementMethod
import android.text.style.AbsoluteSizeSpan
import android.text.style.ClickableSpan
import android.text.style.ForegroundColorSpan
import android.text.style.LineHeightSpan
import android.text.style.TypefaceSpan
import android.util.TypedValue
import android.view.View
import android.widget.TextView
import kotlin.math.roundToInt
import org.json.JSONObject

internal class LabelView(context: Context) : TextView(context) {
    private var linePixels: Int? = null

    fun applyText(props: JSONObject) {
        val unit = if (props.isNull("scale_with")) TypedValue.COMPLEX_UNIT_DIP else TypedValue.COMPLEX_UNIT_SP
        val size = props.optDouble("font_size").toFloat()
        if (size > 0f) setTextSize(unit, size)
        val height = props.optDouble("line_height").toFloat()
        val pixels = when {
            height.isNaN() -> null
            size > 0f -> (height * (textSize / size)).roundToInt()
            else -> TypedValue.applyDimension(unit, height, resources.displayMetrics).roundToInt()
        }?.coerceAtLeast(1)
        val value = props.getString("text")
        if (pixels != linePixels || text.toString() != value) {
            linePixels = pixels
            showText(value)
        }
    }

    fun showText(value: String) {
        val height = linePixels
        if (height == null || value.isEmpty()) {
            text = value
            return
        }
        val span = LineHeightSpan { _, _, _, _, _, metrics ->
            metrics.ascent = (metrics.ascent + metrics.descent - height) shr 1
            metrics.descent = metrics.ascent + height
            metrics.top = metrics.ascent
            metrics.bottom = metrics.descent
        }
        text = SpannableString(value).apply {
            setSpan(span, 0, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        }
    }
}

internal object Typography {
    private val fonts = mutableMapOf<String, Typeface?>()

    fun apply(label: TextView, props: JSONObject) {
        val weight = if (props.isNull("weight")) null else props.getString("weight")
        label.typeface = Typeface.DEFAULT
        label.letterSpacing = 0f
        Palette.textStyle(label, props.getString("style"), weight)
        if (label is LabelView) label.applyText(props)
        if (!props.isNull("font")) {
            val asset = props.getString("font")
            if (!fonts.containsKey(asset)) {
                fonts[asset] = try {
                    Typeface.createFromAsset(label.context.assets, asset)
                } catch (_: RuntimeException) {
                    null
                }
            }
            fonts[asset]?.let { label.typeface = it }
        }
        if (!props.isNull("letter_spacing") && label.textSize > 0f) {
            val density = label.resources.displayMetrics.density
            label.letterSpacing = props.getDouble("letter_spacing").toFloat() * density / label.textSize
        }
    }
}

internal class RichLabelElement(host: Host, id: Int) : ControlElement(host, id, "flexible") {
    private val label = TextView(host.context())

    override fun view() = label

    override fun apply(props: JSONObject) {
        val parts = props.getJSONArray("spans")
        val result = SpannableStringBuilder()
        val metrics = TextView(host.context())
        var hasLinks = false
        for (i in 0 until parts.length()) {
            val part = parts.getJSONObject(i)
            val start = result.length
            result.append(part.getString("text"))
            if (start == result.length) continue
            fun span(value: Any) {
                result.setSpan(value, start, result.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
            }
            Typography.apply(metrics, part)
            span(AbsoluteSizeSpan(metrics.textSize.toInt()))
            span(TypefaceSpan(metrics.typeface))
            span(ForegroundColorSpan(Palette.color(label.context, part.getString("color"))))
            if (!part.isNull("link")) {
                hasLinks = true
                val index = part.getInt("link")
                span(object : ClickableSpan() {
                    override fun onClick(widget: View) {
                        Native.input(this@RichLabelElement.id, Native.TEXT_LINK, Native.INDEX, index.toDouble(), null)
                    }

                    override fun updateDrawState(ds: TextPaint) {
                        ds.isUnderlineText = true
                    }
                })
            }
        }
        label.movementMethod = if (hasLinks) LinkMovementMethod.getInstance() else null
        label.text = result
    }
}
