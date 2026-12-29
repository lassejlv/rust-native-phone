package dev.rustnative.phone

import android.content.Context
import android.view.LayoutInflater
import android.view.View
import android.widget.DatePicker
import android.widget.TimePicker
import java.util.GregorianCalendar
import org.json.JSONObject

internal fun localDay(parts: JSONObject): Long = GregorianCalendar().apply {
    clear()
    set(parts.getInt("year"), parts.getInt("month") - 1, parts.getInt("day"))
}.timeInMillis

internal class CalendarWheels(context: Context, parent: StackLayout, private val id: Int) {
    val view: View = LayoutInflater.from(context).inflate(R.layout.rnp_calendar_wheels, parent, false)
    private val day = view.requireViewById<DatePicker>(R.id.rnp_day)
    private val clock = view.requireViewById<TimePicker>(R.id.rnp_clock)
    private var applying = false
    private val first = day.minDate
    private val last = day.maxDate

    init {
        day.init(day.year, day.month, day.dayOfMonth) { _, _, _, _ -> change() }
        clock.setIs24HourView(android.text.format.DateFormat.is24HourFormat(context))
        clock.setOnTimeChangedListener { _, _, _ -> change() }
    }

    fun apply(props: JSONObject) {
        applying = true
        val date = props.optJSONObject("date")
        val time = props.optJSONObject("time")
        day.visibility = if (date == null) View.GONE else View.VISIBLE
        clock.visibility = if (time == null) View.GONE else View.VISIBLE
        if (date != null) {
            val current = localDay(date)
            val min = props.optJSONObject("min_date")?.let(::localDay) ?: minOf(current, first)
            val max = props.optJSONObject("max_date")?.let(::localDay) ?: maxOf(current, last)
            if (min > day.maxDate) day.maxDate = max
            if (day.minDate != min) day.minDate = min
            if (day.maxDate != max) day.maxDate = max
            val year = date.getInt("year")
            val month = date.getInt("month") - 1
            val number = date.getInt("day")
            if (day.year != year || day.month != month || day.dayOfMonth != number) {
                day.updateDate(year, month, number)
            }
        }
        if (time != null) {
            clock.hour = time.getInt("hour")
            clock.minute = time.getInt("minute")
        }
        applying = false
    }

    private fun change() {
        if (applying) return
        val date = day.year * 10000L + (day.month + 1) * 100 + day.dayOfMonth
        val time = clock.hour * 100L + clock.minute
        val (kind, value) = when {
            day.visibility == View.GONE -> Native.TIME to time
            clock.visibility == View.GONE -> Native.DATE to date
            else -> Native.DATE_TIME to (date * 10000L + time)
        }
        Native.input(id, Native.CHANGE, kind, value.toDouble(), null)
    }
}
