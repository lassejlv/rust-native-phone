package dev.rustnative.phone

import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Paint
import android.text.Editable
import android.text.InputType
import android.text.TextUtils
import android.text.TextWatcher
import android.view.Gravity
import android.view.Menu
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.inputmethod.EditorInfo
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.appcompat.widget.PopupMenu
import androidx.core.view.SoftwareKeyboardControllerCompat
import com.google.android.material.R
import com.google.android.material.button.MaterialButton
import com.google.android.material.button.MaterialButtonToggleGroup
import com.google.android.material.datepicker.MaterialDatePicker
import com.google.android.material.divider.MaterialDivider
import com.google.android.material.materialswitch.MaterialSwitch
import com.google.android.material.progressindicator.CircularProgressIndicator
import com.google.android.material.progressindicator.LinearProgressIndicator
import com.google.android.material.slider.Slider
import com.google.android.material.textfield.TextInputEditText
import com.google.android.material.textfield.TextInputLayout
import java.text.DateFormat
import java.util.Calendar
import java.util.Date
import java.util.GregorianCalendar
import java.util.TimeZone
import org.json.JSONArray
import org.json.JSONObject

/** Elements without children. */
internal abstract class ControlElement(host: Host, id: Int, growth: String) : Element(host, id) {
    init {
        this.growth = growth
    }

    companion object {
        fun create(host: Host, id: Int, kind: String, inRow: Boolean): Element = when (kind) {
            "label" -> LabelControl(host, id)
            "icon" -> IconControl(host, id)
            "image" -> ImageElement(host, id)
            "button" -> ButtonControl(host, id)
            "text_field" -> FieldControl(host, id, inRow, multiline = false)
            "text_area" -> FieldControl(host, id, inRow, multiline = true)
            "toggle" -> ToggleControl(host, id)
            "slider" -> SliderControl(host, id)
            "picker" -> PickerControl(host, id)
            "date_picker" -> DateControl(host, id)
            "progress" -> ProgressControl(host, id)
            "divider" -> PlainControl(host, id, MaterialDivider(host.context()), "fixed")
            "native" -> PlainControl(host, id, FrameLayout(host.context()), "flexible")
            else -> PlainControl(host, id, Gap(host.context()), "spacer")
        }

        fun hideKeyboard(view: View) {
            SoftwareKeyboardControllerCompat(view).hide()
            view.clearFocus()
        }
    }

    /** Takes no space of its own, where a plain view would take all it is offered. */
    private class Gap(context: Context) : View(context) {
        override fun onMeasure(widthSpec: Int, heightSpec: Int) {
            setMeasuredDimension(resolveSize(0, widthSpec), resolveSize(0, heightSpec))
        }
    }

    /** A view without settings, or a frame around one made by app code. */
    class PlainControl(host: Host, id: Int, private val view: View, growth: String) :
        ControlElement(host, id, growth) {
        fun fill(view: View) {
            (this.view as FrameLayout).addView(view, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        }

        override fun view() = view

        override fun apply(props: JSONObject) {}
    }

    private class LabelControl(host: Host, id: Int) : ControlElement(host, id, "flexible") {
        private val label = TextView(host.context())

        override fun view() = label

        override fun apply(props: JSONObject) {
            val weight = if (props.isNull("weight")) null else props.getString("weight")
            Palette.textStyle(label, props.getString("style"), weight)
            label.setTextColor(Palette.color(host.context(), props.getString("color")))
            val text = props.getString("text")
            if (label.text.toString() != text) label.text = text
            val lines = props.getInt("lines")
            label.maxLines = if (lines == 0) Int.MAX_VALUE else lines
            label.ellipsize = if (lines == 0) null else TextUtils.TruncateAt.END
            label.gravity = when (props.getString("align")) {
                "center" -> Gravity.CENTER_HORIZONTAL
                "end" -> Gravity.END
                else -> Gravity.START
            }
            val struck = Paint.STRIKE_THRU_TEXT_FLAG
            label.paintFlags = if (props.getBoolean("strikethrough")) {
                label.paintFlags or struck
            } else {
                label.paintFlags and struck.inv()
            }
        }
    }

    private class IconControl(host: Host, id: Int) : ControlElement(host, id, "fixed") {
        private val frame = FrameLayout(host.context())
        private val image = ImageView(host.context())

        init {
            frame.addView(image, FrameLayout.LayoutParams(0, 0, Gravity.CENTER))
        }

        override fun view() = frame

        override fun apply(props: JSONObject) {
            val size = Palette.dp(host.context(), props.getDouble("size"))
            image.layoutParams = FrameLayout.LayoutParams(size, size, Gravity.CENTER)
            image.setImageDrawable(Palette.icon(host.context(), props.getString("icon")))
            image.setColorFilter(Palette.color(host.context(), props.getString("color")))
        }
    }

    private class ButtonControl(host: Host, id: Int) : ControlElement(host, id, "fixed") {
        private val frame = FrameLayout(host.context())
        private lateinit var button: MaterialButton
        private var style = 0

        override fun pressTarget() = button

        override fun view() = frame

        override fun apply(props: JSONObject) {
            val title = props.getString("title")
            val iconOnly = title.isEmpty()
            val look = props.getString("style")
            val next = attr(look, iconOnly)
            if (!::button.isInitialized || next != style) {
                style = next
                frame.removeAllViews()
                button = MaterialButton(host.context(), null, style)
                button.setOnClickListener { Native.send(id, Native.PRESS) }
                if (!iconOnly && look != "plain") {
                    button.minHeight = Palette.dp(host.context(), 52)
                    button.insetTop = 0
                    button.insetBottom = 0
                }
                frame.addView(button, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
            }
            button.text = title
            if (props.isNull("icon")) {
                button.icon = null
            } else {
                button.icon = Palette.icon(host.context(), props.getString("icon"))
                button.iconGravity = MaterialButton.ICON_GRAVITY_TEXT_START
            }
            button.contentDescription = frame.contentDescription
            button.isEnabled = props.getBoolean("enabled")
            if (props.getString("role") == "destructive") {
                val red = Palette.color(host.context(), "destructive")
                if (look == "filled") {
                    button.backgroundTintList = ColorStateList.valueOf(red)
                    button.setTextColor(Palette.attr(host.context(), R.attr.colorOnError))
                } else {
                    button.setTextColor(red)
                    button.iconTint = ColorStateList.valueOf(red)
                }
            }
        }

        private fun attr(look: String, iconOnly: Boolean): Int = when (look) {
            "tonal" ->
                if (iconOnly) R.attr.materialIconButtonFilledTonalStyle else R.attr.materialButtonTonalStyle
            "plain" ->
                if (iconOnly) R.attr.materialIconButtonStyle else androidx.appcompat.R.attr.borderlessButtonStyle
            "outlined" ->
                if (iconOnly) R.attr.materialIconButtonOutlinedStyle else R.attr.materialButtonOutlinedStyle
            else ->
                if (iconOnly) R.attr.materialIconButtonFilledStyle else R.attr.materialButtonStyle
        }
    }

    private class FieldControl(host: Host, id: Int, inRow: Boolean, private val multiline: Boolean) :
        ControlElement(host, id, "fill") {
        private val box: TextInputLayout?
        private val field: EditText
        private var applying = false
        private var submits = false

        init {
            val context = host.context()
            if (inRow) {
                box = null
                field = EditText(context)
                field.background = null
                field.setPadding(0, 0, 0, 0)
                Palette.textStyle(field, "body", null)
            } else {
                box = TextInputLayout(context, null, R.attr.textInputOutlinedStyle)
                val radius = Palette.dp(context, 14).toFloat()
                box.setBoxCornerRadii(radius, radius, radius, radius)
                field = TextInputEditText(box.context)
                box.addView(field)
            }
            field.addTextChangedListener(object : TextWatcher {
                override fun beforeTextChanged(text: CharSequence, start: Int, count: Int, after: Int) {}

                override fun onTextChanged(text: CharSequence, start: Int, before: Int, count: Int) {}

                override fun afterTextChanged(text: Editable) {
                    if (!applying) {
                        Native.input(id, Native.CHANGE, Native.TEXT, 0.0, text.toString())
                    }
                }
            })
            field.setOnEditorActionListener { _, _, _ ->
                if (multiline) return@setOnEditorActionListener false
                if (submits) Native.send(id, Native.SUBMIT) else hideKeyboard(field)
                true
            }
        }

        override fun view(): View = box ?: field

        override fun focus() {
            field.requestFocus()
            field.post {
                SoftwareKeyboardControllerCompat(field).show()
            }
        }

        override fun apply(props: JSONObject) {
            applying = true
            val text = props.getString("text")
            if (field.text.toString() != text) {
                field.setText(text)
                field.setSelection(text.length)
            }
            val hint = props.getString("placeholder")
            if (box == null) field.hint = hint else box.hint = hint
            if (multiline) {
                setInputType(
                    InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE or
                        InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
                )
                field.minLines = 4
                field.gravity = Gravity.TOP or Gravity.START
            } else {
                submits = props.getBoolean("submits")
                val secure = props.getBoolean("secure")
                setInputType(inputType(props.getString("keyboard"), secure))
                field.imeOptions = EditorInfo.IME_ACTION_DONE
                field.isEnabled = props.getBoolean("enabled")
                if (box != null) {
                    val mode = if (secure) {
                        TextInputLayout.END_ICON_PASSWORD_TOGGLE
                    } else {
                        TextInputLayout.END_ICON_NONE
                    }
                    if (box.endIconMode != mode) box.endIconMode = mode
                }
            }
            applying = false
        }

        private fun setInputType(type: Int) {
            if (field.inputType != type) field.inputType = type
        }

        private fun inputType(keyboard: String, secure: Boolean): Int {
            if (secure) return InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
            return when (keyboard) {
                "number" -> InputType.TYPE_CLASS_NUMBER
                "decimal" -> InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_FLAG_DECIMAL
                "email" -> InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS
                "phone" -> InputType.TYPE_CLASS_PHONE
                "url" -> InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI
                else -> InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
            }
        }
    }

    private class ToggleControl(host: Host, id: Int) : ControlElement(host, id, "flexible") {
        private val toggle = MaterialSwitch(host.context())
        private var applying = false

        init {
            Palette.textStyle(toggle, "body", null)
            toggle.setTextColor(Palette.color(host.context(), "primary"))
            toggle.setOnCheckedChangeListener { _, on ->
                if (!applying) {
                    Native.input(id, Native.CHANGE, Native.BOOL, if (on) 1.0 else 0.0, null)
                }
            }
        }

        override fun view() = toggle

        override fun apply(props: JSONObject) {
            applying = true
            val title = props.getString("title")
            growth = if (title.isEmpty()) "fixed" else "flexible"
            toggle.text = title
            toggle.isChecked = props.getBoolean("on")
            toggle.isEnabled = props.getBoolean("enabled")
            applying = false
        }
    }

    private class SliderControl(host: Host, id: Int) : ControlElement(host, id, "fill") {
        private val slider = Slider(host.context())

        init {
            slider.addOnChangeListener { _, value, byUser ->
                if (byUser) {
                    Native.input(id, Native.CHANGE, Native.NUMBER, value.toDouble(), null)
                }
            }
        }

        override fun view() = slider

        override fun apply(props: JSONObject) {
            val min = props.getDouble("min").toFloat()
            val max = props.getDouble("max").toFloat()
            val step = props.getDouble("step").toFloat()
            var value = props.getDouble("value").toFloat()
            if (step > 0) {
                value = min + Math.round((value - min) / step) * step
            }
            slider.stepSize = 0f
            slider.valueFrom = min
            slider.valueTo = max
            slider.value = maxOf(min, minOf(max, value))
            slider.stepSize = step
        }
    }

    /** A title on one side and a control on the other. */
    private abstract class TitledControl(host: Host, id: Int) : ControlElement(host, id, "flexible") {
        val row = StackLayout(host.context(), true)
        val title = TextView(host.context())

        init {
            row.spacing = Palette.dp(host.context(), 12)
            Palette.textStyle(title, "body", null)
            title.setTextColor(Palette.color(host.context(), "primary"))
            add(title, "flexible")
        }

        fun add(view: View, growth: String) {
            row.addView(view)
            (view.layoutParams as StackLayout.Params).growth = growth
        }

        fun setTitle(text: String) {
            title.text = text
            title.visibility = if (text.isEmpty()) View.GONE else View.VISIBLE
        }

        fun menuButton(): MaterialButton {
            val button = MaterialButton(host.context(), null, androidx.appcompat.R.attr.borderlessButtonStyle)
            button.icon = Palette.icon(host.context(), "rnp_arrow_drop_down")
            button.iconGravity = MaterialButton.ICON_GRAVITY_END
            button.setPaddingRelative(button.paddingStart, 0, 0, 0)
            return button
        }

        override fun view() = row
    }

    private class PickerControl(host: Host, id: Int) : TitledControl(host, id) {
        private val menu = menuButton()
        private val segments = MaterialButtonToggleGroup(host.context())
        private var options = JSONArray()
        private var applying = false

        init {
            menu.setOnClickListener { open() }
            add(menu, "fixed")
            segments.isSingleSelection = true
            segments.isSelectionRequired = true
            segments.addOnButtonCheckedListener { group, button, on ->
                if (on && !applying) {
                    val index = group.indexOfChild(group.findViewById<View>(button))
                    Native.input(id, Native.CHANGE, Native.INDEX, index.toDouble(), null)
                }
            }
            add(segments, "fill")
        }

        private fun open() {
            val popup = PopupMenu(host.context(), menu, Gravity.END)
            for (i in 0 until options.length()) {
                popup.menu.add(Menu.NONE, i, i, options.optString(i))
            }
            popup.setOnMenuItemClickListener { item ->
                Native.input(id, Native.CHANGE, Native.INDEX, item.itemId.toDouble(), null)
                true
            }
            popup.show()
        }

        override fun apply(props: JSONObject) {
            val segmented = props.getString("style") == "segmented"
            val next = props.getJSONArray("options")
            val selected = props.getInt("selected")
            val title = props.getString("title")
            setTitle(if (segmented) "" else title)
            menu.visibility = if (segmented) View.GONE else View.VISIBLE
            segments.visibility = if (segmented) View.VISIBLE else View.GONE
            val selectedText = next.optString(selected)
            menu.text = selectedText
            menu.contentDescription = "$title, $selectedText"
            applying = true
            if (segmented && next.toString() != options.toString()) {
                segments.removeAllViews()
                for (i in 0 until next.length()) {
                    val button = MaterialButton(host.context(), null, R.attr.materialButtonOutlinedStyle)
                    button.id = View.generateViewId()
                    button.text = next.getString(i)
                    segments.addView(button, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
                }
            }
            options = next
            if (segmented && selected < segments.childCount) {
                segments.check(segments.getChildAt(selected).id)
            }
            applying = false
        }
    }

    private class DateControl(host: Host, id: Int) : TitledControl(host, id) {
        private val button = menuButton()
        private val utc = TimeZone.getTimeZone("UTC")
        private var date = 0L

        init {
            button.setOnClickListener { open() }
            add(button, "fixed")
        }

        private fun open() {
            val picker = MaterialDatePicker.Builder.datePicker()
                .setTitleText(title.text)
                .setSelection(date)
                .build()
            picker.addOnPositiveButtonClickListener { chosen ->
                val day = GregorianCalendar(utc)
                day.timeInMillis = chosen
                val packed = day[Calendar.YEAR] * 10000 +
                    (day[Calendar.MONTH] + 1) * 100 +
                    day[Calendar.DAY_OF_MONTH]
                Native.input(id, Native.CHANGE, Native.DATE, packed.toDouble(), null)
            }
            picker.show(host.activity().supportFragmentManager, "date")
        }

        override fun apply(props: JSONObject) {
            setTitle(props.getString("title"))
            val parts = props.getJSONObject("date")
            val day = GregorianCalendar(utc)
            day.clear()
            day.set(parts.getInt("year"), parts.getInt("month") - 1, parts.getInt("day"))
            date = day.timeInMillis
            val format = DateFormat.getDateInstance(DateFormat.MEDIUM)
            format.timeZone = utc
            button.text = format.format(Date(date))
        }
    }

    private class ProgressControl(host: Host, id: Int) : ControlElement(host, id, "fill") {
        companion object {
            private const val STEPS = 1000
        }

        private val frame = FrameLayout(host.context())
        private val bar = LinearProgressIndicator(host.context())
        private val spinner = CircularProgressIndicator(host.context())

        init {
            bar.max = STEPS
            spinner.isIndeterminate = true
            spinner.indicatorSize = Palette.dp(host.context(), 28)
            frame.addView(bar, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.CENTER))
            frame.addView(spinner, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.CENTER))
        }

        override fun view() = frame

        override fun apply(props: JSONObject) {
            val unknown = props.isNull("value")
            bar.visibility = if (unknown) View.GONE else View.VISIBLE
            spinner.visibility = if (unknown) View.VISIBLE else View.GONE
            growth = if (unknown) "fixed" else "fill"
            if (!unknown) {
                bar.setProgressCompat((props.getDouble("value") * STEPS).toInt(), bar.isLaidOut)
            }
        }
    }
}
