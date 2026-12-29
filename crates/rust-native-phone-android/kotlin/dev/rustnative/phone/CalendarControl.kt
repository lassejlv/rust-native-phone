package dev.rustnative.phone

import android.app.DatePickerDialog
import android.app.TimePickerDialog
import android.content.Context
import android.content.res.Configuration
import android.view.ContextThemeWrapper
import android.view.View
import com.google.android.material.datepicker.CalendarConstraints
import com.google.android.material.datepicker.CompositeDateValidator
import com.google.android.material.datepicker.DateValidatorPointBackward
import com.google.android.material.datepicker.DateValidatorPointForward
import com.google.android.material.datepicker.MaterialDatePicker
import com.google.android.material.timepicker.MaterialTimePicker
import com.google.android.material.timepicker.TimeFormat
import java.text.DateFormat
import java.util.Calendar
import java.util.GregorianCalendar
import java.util.Locale
import java.util.TimeZone
import org.json.JSONObject

internal class CalendarControl(host: Host, id: Int) : ControlElement.TitledControl(host, id) {
    private val button = menuButton()
    private val utc = TimeZone.getTimeZone("UTC")
    private val stack = StackLayout(host.context(), false)
    private var wheels: CalendarWheels? = null
    private var locale: Locale? = null

    override fun view() = stack

    override fun accessibilityTarget() = wheels?.view ?: button

    init {
        add(button, "fixed")
        stack.addView(row)
    }

    private fun day(parts: JSONObject): Long = GregorianCalendar(utc).apply {
        clear()
        set(parts.getInt("year"), parts.getInt("month") - 1, parts.getInt("day"))
    }.timeInMillis

    override fun apply(props: JSONObject) {
        setTitle(props.getString("title"))
        val options = props.getJSONObject("options")
        val inline = options.getString("style") == "wheels"
        val language = if (options.isNull("locale")) null else {
            Locale.forLanguageTag(options.getString("locale").replace('_', '-'))
        }
        if (locale != language || !inline) {
            wheels?.let { stack.removeView(it.view) }
            wheels = null
        }
        locale = language
        fun pickerContext() = if (language == null) host.context() else {
            ContextThemeWrapper(host.context(), 0).apply {
                applyOverrideConfiguration(Configuration().apply { setLocale(language) })
            }
        }
        button.visibility = if (inline) View.GONE else View.VISIBLE
        if (inline) {
            val picker = wheels ?: CalendarWheels(pickerContext(), stack, id).also {
                wheels = it
                stack.addView(it.view)
            }
            picker.apply(props)
            return
        }
        val context = pickerContext()
        val date = props.optJSONObject("date")
        val clock = props.optJSONObject("time")
        val zone = if (props.isNull("time_zone")) utc else TimeZone.getTimeZone(props.getString("time_zone"))
        val local = GregorianCalendar(zone).apply {
            clear()
            date?.let {
                set(it.getInt("year"), it.getInt("month") - 1, it.getInt("day"))
            }
            if (clock != null) {
                set(Calendar.HOUR_OF_DAY, clock.getInt("hour"))
                set(Calendar.MINUTE, clock.getInt("minute"))
            }
        }.time
        val parts = mutableListOf<String>()
        if (date != null) {
            val format = DateFormat.getDateInstance(DateFormat.MEDIUM, language ?: Locale.getDefault())
            format.timeZone = zone
            parts.add(format.format(local))
        }
        if (clock != null) {
            val format = android.text.format.DateFormat.getTimeFormat(context)
            format.timeZone = zone
            parts.add(format.format(local))
        }
        button.text = parts.joinToString(" ")
        button.contentDescription = "${title.text}, ${button.text}"
        button.setOnClickListener {
            if (language != null) localizedDialog(context, props, clock)
            else if (date != null) openDate(props, day(date), clock)
            else if (clock != null) openTime(clock, null)
        }
    }

    private fun localizedDialog(context: Context, props: JSONObject, time: JSONObject?) {
        fun chooseTime(day: Long?) {
            if (time == null) return
            TimePickerDialog(context, { _, hour, minute ->
                sendTime(day, hour, minute)
            }, time.getInt("hour"), time.getInt("minute"), android.text.format.DateFormat.is24HourFormat(context))
                .show()
        }
        val date = props.optJSONObject("date") ?: return chooseTime(null)
        val dialog = DatePickerDialog(context, { _, year, month, day ->
            val packed = year * 10000L + (month + 1) * 100 + day
            if (time == null) Native.input(id, Native.CHANGE, Native.DATE, packed.toDouble(), null)
            else chooseTime(packed)
        }, date.getInt("year"), date.getInt("month") - 1, date.getInt("day"))
        props.optJSONObject("min_date")?.let { dialog.datePicker.minDate = localDay(it) }
        props.optJSONObject("max_date")?.let { dialog.datePicker.maxDate = localDay(it) }
        dialog.show()
    }

    private fun openDate(props: JSONObject, date: Long, time: JSONObject?) {
        val bounds = CalendarConstraints.Builder().setOpenAt(date)
        val year = props.getJSONObject("date").getInt("year")
        if (year < 1900) bounds.setStart(date)
        if (year > 2100) bounds.setEnd(date)
        val validators = mutableListOf<CalendarConstraints.DateValidator>()
        props.optJSONObject("min_date")?.let {
            val start = day(it)
            bounds.setStart(start)
            validators.add(DateValidatorPointForward.from(start))
        }
        props.optJSONObject("max_date")?.let {
            val end = day(it)
            bounds.setEnd(end)
            validators.add(DateValidatorPointBackward.before(end))
        }
        if (validators.isNotEmpty()) bounds.setValidator(CompositeDateValidator.allOf(validators))
        val picker = MaterialDatePicker.Builder.datePicker()
            .setTitleText(title.text)
            .setCalendarConstraints(bounds.build())
            .setSelection(date)
            .build()
        picker.addOnPositiveButtonClickListener { chosen ->
            val selected = GregorianCalendar(utc).apply { timeInMillis = chosen }
            val packed = selected[Calendar.YEAR] * 10000L +
                (selected[Calendar.MONTH] + 1) * 100 + selected[Calendar.DAY_OF_MONTH]
            if (time == null) Native.input(id, Native.CHANGE, Native.DATE, packed.toDouble(), null)
            else openTime(time, packed)
        }
        picker.show(host.activity().supportFragmentManager, "date")
    }

    private fun openTime(time: JSONObject, day: Long?) {
        val full = android.text.format.DateFormat.is24HourFormat(host.context())
        val picker = MaterialTimePicker.Builder()
            .setTitleText(title.text)
            .setTimeFormat(if (full) TimeFormat.CLOCK_24H else TimeFormat.CLOCK_12H)
            .setHour(time.getInt("hour"))
            .setMinute(time.getInt("minute"))
            .build()
        picker.addOnPositiveButtonClickListener { sendTime(day, picker.hour, picker.minute) }
        picker.show(host.activity().supportFragmentManager, "time")
    }

    private fun sendTime(day: Long?, hour: Int, minute: Int) {
        val packed = (day ?: 0L) * 10000L + hour * 100 + minute
        val type = if (day == null) Native.TIME else Native.DATE_TIME
        Native.input(id, Native.CHANGE, type, packed.toDouble(), null)
    }
}
