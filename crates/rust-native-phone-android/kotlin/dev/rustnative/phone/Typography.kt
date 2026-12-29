package dev.rustnative.phone

import android.graphics.Typeface
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.TextPaint
import android.text.method.LinkMovementMethod
import android.text.style.AbsoluteSizeSpan
import android.text.style.ClickableSpan
import android.text.style.ForegroundColorSpan
import android.text.style.TypefaceSpan
import android.view.View
import android.widget.TextView
import org.json.JSONObject

internal object Typography {
    private val fonts = mutableMapOf<String, Typeface?>()

    fun apply(label: TextView, props: JSONObject) {
        val weight = if (props.isNull("weight")) null else props.getString("weight")
        label.typeface = Typeface.DEFAULT
        label.letterSpacing = 0f
        Palette.textStyle(label, props.getString("style"), weight)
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
