package dev.rustnative.phone

import com.google.android.material.datepicker.CalendarConstraints
import com.google.android.material.datepicker.CompositeDateValidator
import com.google.android.material.datepicker.DateValidatorPointBackward
import com.google.android.material.datepicker.DateValidatorPointForward
import com.google.android.material.datepicker.MaterialDatePicker
import com.google.android.material.timepicker.MaterialTimePicker
import com.google.android.material.timepicker.TimeFormat
import java.text.DateFormat
import java.util.Calendar
import java.util.Date
import java.util.GregorianCalendar
import java.util.TimeZone
import org.json.JSONObject

internal class CalendarControl(host: Host, id: Int) : ControlElement.TitledControl(host, id) {
    private val button = menuButton()
    private val utc = TimeZone.getTimeZone("UTC")

    override fun accessibilityTarget() = button

    init {
        add(button, "fixed")
    }

    private fun day(parts: JSONObject): Long = GregorianCalendar(utc).apply {
        clear()
        set(parts.getInt("year"), parts.getInt("month") - 1, parts.getInt("day"))
    }.timeInMillis

    override fun apply(props: JSONObject) {
        setTitle(props.getString("title"))
        val date = props.optJSONObject("date")?.let(::day)
        val time = props.optJSONObject("time")
        val parts = mutableListOf<String>()
        if (date != null) {
            val format = DateFormat.getDateInstance(DateFormat.MEDIUM)
            format.timeZone = utc
            parts.add(format.format(Date(date)))
        }
        if (time != null) {
            val format = android.text.format.DateFormat.getTimeFormat(host.context())
            format.timeZone = utc
            parts.add(format.format(Date((time.getInt("hour") * 60 + time.getInt("minute")) * 60000L)))
        }
        button.text = parts.joinToString(" ")
        button.contentDescription = "${title.text}, ${button.text}"
        button.setOnClickListener {
            if (date != null) openDate(props, date, time)
            else if (time != null) openTime(time, null)
        }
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
        picker.addOnPositiveButtonClickListener {
            val packed = (day ?: 0L) * 10000L + picker.hour * 100 + picker.minute
            val type = if (day == null) Native.TIME else Native.DATE_TIME
            Native.input(id, Native.CHANGE, type, packed.toDouble(), null)
        }
        picker.show(host.activity().supportFragmentManager, "time")
    }
}
