package dev.rustnative.phone

import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.LinearLayout
import org.json.JSONObject

internal class GridElement(host: Host, id: Int) : Element(host, id) {
    private val grid = LinearLayout(host.context()).apply { orientation = LinearLayout.VERTICAL }
    private var columns = 1
    private var gap = 0
    private var cells = emptyList<Element>()

    init {
        growth = "fill"
    }

    override fun view() = grid

    override fun apply(props: JSONObject) {
        val next = props.getInt("columns")
        val spacing = Palette.dp(host.context(), props.getDouble("spacing"))
        if (next == columns && spacing == gap) return
        columns = next
        gap = spacing
        setChildren(cells)
    }

    override fun setChildren(children: List<Element>) {
        cells = children
        grid.removeAllViews()
        for ((index, group) in children.chunked(columns).withIndex()) {
            val row = LinearLayout(host.context())
            row.weightSum = columns.toFloat()
            grid.addView(row, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply {
                if (index > 0) topMargin = gap
            })
            for (column in 0 until columns) {
                val cell = StackLayout(host.context(), horizontal = false)
                row.addView(cell, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f).apply {
                    if (column > 0) marginStart = gap
                })
                group.getOrNull(column)?.let { StackElement.arrange(cell, listOf(it)) }
            }
        }
    }
}
