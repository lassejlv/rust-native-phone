package dev.rustnative.phone

import android.content.Context
import android.content.res.Configuration
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.Drawable
import android.util.TypedValue
import android.view.View
import android.widget.TextView
import androidx.appcompat.content.res.AppCompatResources
import com.google.android.material.R
import com.google.android.material.color.MaterialColors

/** Colors, text styles and icons from the app's Material theme. */
internal object Palette {
    fun dp(context: Context, points: Number): Int {
        val pixels = TypedValue.applyDimension(
            TypedValue.COMPLEX_UNIT_DIP,
            points.toFloat(),
            context.resources.displayMetrics
        )
        return Math.round(pixels)
    }

    fun attr(context: Context, attr: Int): Int =
        MaterialColors.getColor(context, attr, Color.TRANSPARENT)

    fun color(context: Context, name: String): Int = when (name) {
        "primary" -> attr(context, R.attr.colorOnSurface)
        "secondary" -> attr(context, R.attr.colorOnSurfaceVariant)
        "tertiary" -> attr(context, R.attr.colorOutline)
        "accent" -> attr(context, androidx.appcompat.R.attr.colorPrimary)
        "on_accent" -> attr(context, R.attr.colorOnPrimary)
        "destructive" -> attr(context, androidx.appcompat.R.attr.colorError)
        "background" -> attr(context, R.attr.colorSurface)
        "surface" -> attr(context, R.attr.colorSurfaceContainer)
        "clear" -> Color.TRANSPARENT
        else -> {
            val slash = name.indexOf('/')
            Color.parseColor(if (isDark(context)) name.substring(slash + 1) else name.substring(0, slash))
        }
    }

    private fun isDark(context: Context): Boolean {
        val mode = context.resources.configuration.uiMode
        return mode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES
    }

    fun textStyle(view: TextView, style: String, weight: String?) {
        val appearance = when (style) {
            "display" -> R.style.TextAppearance_Material3_HeadlineLarge
            "title" -> R.style.TextAppearance_Material3_TitleLarge
            "headline" -> R.style.TextAppearance_Material3_TitleMedium
            "callout" -> R.style.TextAppearance_Material3_BodyMedium
            "caption" -> R.style.TextAppearance_Material3_BodySmall
            else -> R.style.TextAppearance_Material3_BodyLarge
        }
        view.setTextAppearance(appearance)
        if (weight != null) view.typeface = typeface(weight)
    }

    fun typeface(weight: String?): Typeface {
        val thickness = when (weight) {
            "medium" -> 500
            "semibold" -> 600
            "bold" -> 700
            else -> 400
        }
        return Typeface.create(Typeface.DEFAULT, thickness, false)
    }

    fun icon(context: Context, name: String?): Drawable? {
        if (name == null) return null
        val resource = context.resources.getIdentifier(name, "drawable", context.packageName)
        return if (resource == 0) null else AppCompatResources.getDrawable(context, resource)
    }

    fun ripple(view: View): Drawable? {
        val value = TypedValue()
        view.context.theme.resolveAttribute(android.R.attr.selectableItemBackground, value, true)
        return AppCompatResources.getDrawable(view.context, value.resourceId)
    }
}
