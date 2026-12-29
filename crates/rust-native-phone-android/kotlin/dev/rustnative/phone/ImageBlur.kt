@file:Suppress("DEPRECATION")

package dev.rustnative.phone

import android.graphics.Bitmap
import android.graphics.RenderEffect
import android.graphics.Shader
import android.os.Build
import android.renderscript.Allocation
import android.renderscript.RenderScript
import android.renderscript.ScriptIntrinsicBlur
import android.widget.ImageView
import kotlin.math.roundToInt

internal object ImageBlur {
    fun apply(view: ImageView, original: Bitmap?, radius: Float) {
        if (Build.VERSION.SDK_INT >= 31) {
            val effect = if (radius > 0f) {
                RenderEffect.createBlurEffect(radius, radius, Shader.TileMode.CLAMP)
            } else null
            view.setRenderEffect(effect)
            view.setImageBitmap(original)
        } else if (original == null || radius <= 0f) {
            view.setImageBitmap(original)
        } else {
            val scale = (25f / radius).coerceAtMost(1f)
            val input = original.copy(Bitmap.Config.ARGB_8888, false) ?: return view.setImageBitmap(null)
            val source = Bitmap.createScaledBitmap(
                input,
                (input.width * scale).roundToInt().coerceAtLeast(1),
                (input.height * scale).roundToInt().coerceAtLeast(1),
                true,
            )
            val output = Bitmap.createBitmap(source.width, source.height, Bitmap.Config.ARGB_8888)
            val rs = RenderScript.create(view.context)
            try {
                val src = Allocation.createFromBitmap(rs, source)
                val dst = Allocation.createFromBitmap(rs, output)
                val blur = ScriptIntrinsicBlur.create(rs, android.renderscript.Element.U8_4(rs))
                try {
                    blur.setRadius((radius * scale).coerceAtMost(25f))
                    blur.setInput(src)
                    blur.forEach(dst)
                    dst.copyTo(output)
                } finally {
                    blur.destroy()
                    dst.destroy()
                    src.destroy()
                }
            } finally {
                rs.destroy()
            }
            view.setImageBitmap(Bitmap.createScaledBitmap(output, original.width, original.height, true))
        }
    }
}
