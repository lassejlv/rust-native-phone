package dev.rustnative.phone

import android.animation.ValueAnimator
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import android.widget.TextView
import androidx.recyclerview.widget.DefaultItemAnimator
import androidx.recyclerview.widget.DiffUtil
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.ListUpdateCallback
import androidx.recyclerview.widget.RecyclerView
import androidx.swiperefreshlayout.widget.SwipeRefreshLayout
import org.json.JSONObject

/** Rows in a recycler view. A row's views are made when it first scrolls into sight. */
internal class ListElement(host: Host, id: Int) : Element(host, id) {
    private class Item(
        val type: Int,
        val id: Int,
        val title: String = "",
        val position: Int = 0,
        val section: Int = 0,
        val count: Int = 0
    ) {
        /** Only the first and last row of a group look different, so other moves don't matter. */
        fun matches(other: Item): Boolean =
            id == other.id && type == other.type && title == other.title &&
                (position == 0) == (other.position == 0) &&
                (position == count - 1) == (other.position == other.count - 1)
    }

    private class Holder(view: View) : RecyclerView.ViewHolder(view)

    private val drag = KeyboardDrag(host, false)
    private val root = object : SwipeRefreshLayout(host.context()) {
        override fun dispatchTouchEvent(event: MotionEvent): Boolean {
            drag.track(event)
            return super.dispatchTouchEvent(event)
        }
    }
    private val recycler = RecyclerView(host.context())
    private val adapter = Adapter()
    private var items = emptyList<Item>()
    private var sections = IntArray(0)
    private var refreshTop = -1

    init {
        growth = "page"
        val context = host.context()
        root.isEnabled = false
        root.setOnRefreshListener { Native.send(id, Native.REFRESH) }
        recycler.layoutManager = LinearLayoutManager(context)
        recycler.clipToPadding = false
        recycler.itemAnimator = DefaultItemAnimator().apply {
            supportsChangeAnimations = false
        }
        recycler.adapter = adapter
        val side = Palette.dp(context, 16)
        recycler.setPadding(side, 0, side, side)
        root.addView(recycler)
    }

    fun inset(top: Int, bottom: Int) {
        val side = Palette.dp(host.context(), 16)
        recycler.setPadding(side, top, side, bottom + side)
        if (refreshTop != top) {
            refreshTop = top
            root.setProgressViewOffset(false, top, top + 4 * side)
        }
    }

    /** Remember the described rows until [commit]. */
    fun setSections(flat: IntArray) {
        sections = flat
    }

    /** Animate to the described rows. Each section is its id, its row count and its row ids. */
    fun commit() {
        val next = mutableListOf<Item>()
        var i = 0
        while (i < sections.size) {
            val section = sections[i++]
            val count = sections[i++]
            val titles = host.get(section) as SectionElement
            if (titles.header.isNotEmpty()) {
                next.add(Item(HEADER, section, titles.header))
            } else if (next.isNotEmpty()) {
                next.add(Item(GAP, section))
            }
            for (row in 0 until count) {
                next.add(Item(ROW, sections[i++], position = row, section = section, count = count))
            }
            if (titles.footer.isNotEmpty()) {
                next.add(Item(FOOTER, section, titles.footer))
            }
        }

        val old = items
        val shorter = minOf(old.size, next.size)
        var start = 0
        while (start < shorter && old[start].matches(next[start])) {
            start++
        }
        var end = 0
        while (end < shorter - start && old[old.lastIndex - end].matches(next[next.lastIndex - end])) {
            end++
        }
        items = next
        dispatch(old.subList(start, old.size - end), next.subList(start, next.size - end), start)
    }

    /** Tell the recycler what changed in the part of the list that isn't the same as before. */
    private fun dispatch(old: List<Item>, next: List<Item>, offset: Int) {
        if (old.isEmpty() && next.isEmpty()) return
        if (old.isEmpty()) {
            adapter.notifyItemRangeInserted(offset, next.size)
            return
        }
        if (next.isEmpty()) {
            adapter.notifyItemRangeRemoved(offset, old.size)
            return
        }
        val diff = DiffUtil.calculateDiff(object : DiffUtil.Callback() {
            override fun getOldListSize() = old.size

            override fun getNewListSize() = next.size

            override fun areItemsTheSame(before: Int, after: Int): Boolean {
                val a = old[before]
                val b = next[after]
                return a.id == b.id && a.type == b.type
            }

            override fun areContentsTheSame(before: Int, after: Int) = old[before].matches(next[after])
        })
        diff.dispatchUpdatesTo(object : ListUpdateCallback {
            override fun onInserted(position: Int, count: Int) {
                adapter.notifyItemRangeInserted(offset + position, count)
            }

            override fun onRemoved(position: Int, count: Int) {
                adapter.notifyItemRangeRemoved(offset + position, count)
            }

            override fun onMoved(from: Int, to: Int) {
                adapter.notifyItemMoved(offset + from, offset + to)
            }

            override fun onChanged(position: Int, count: Int, payload: Any?) {
                adapter.notifyItemRangeChanged(offset + position, count, payload)
            }
        })
    }

    override fun view(): SwipeRefreshLayout = root

    override fun apply(props: JSONObject) {
        drag.enabled = props.getBoolean("dismiss_keyboard_on_drag")
        val refreshes = !props.isNull("refreshing")
        root.isEnabled = refreshes
        root.isRefreshing = refreshes && props.getBoolean("refreshing")
    }

    fun reveal(child: Int) {
        recycler.post {
            val index = items.indexOfFirst { it.type == ROW && it.id == child }
            if (index < 0) return@post
            if (ValueAnimator.areAnimatorsEnabled()) recycler.smoothScrollToPosition(index)
            else recycler.scrollToPosition(index)
        }
    }

    private inner class Adapter : RecyclerView.Adapter<Holder>() {
        override fun getItemCount() = items.size

        override fun getItemViewType(position: Int) = items[position].type

        override fun onCreateViewHolder(parent: ViewGroup, type: Int): Holder {
            val context = parent.context
            val view = when (type) {
                ROW -> FrameLayout(context)
                GAP -> View(context).apply { minimumHeight = Palette.dp(context, 14) }
                else -> TextView(context).apply {
                    val header = type == HEADER
                    Palette.textStyle(
                        this,
                        if (header) "callout" else "caption",
                        if (header) "medium" else null
                    )
                    setTextColor(Palette.color(context, "secondary"))
                    val side = Palette.dp(context, 16)
                    setPadding(side, Palette.dp(context, if (header) 24 else 8), side, Palette.dp(context, 8))
                }
            }
            view.layoutParams = RecyclerView.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply {
                bottomMargin = if (type == ROW) Palette.dp(context, 2) else 0
            }
            return Holder(view)
        }

        override fun onBindViewHolder(holder: Holder, position: Int) {
            val item = items[position]
            if (item.type == GAP) return
            if (item.type != ROW) {
                (holder.itemView as TextView).text = item.title
                return
            }
            if (host.get(item.id) == null) Native.mount(item.id)
            val frame = holder.itemView as FrameLayout
            val row = host.get(item.id) as RowElement?
            if (row == null) {
                frame.removeAllViews()
                return
            }
            val view = row.view()
            if (view.parent !== frame) {
                frame.removeAllViews()
                Element.detach(view)
                frame.addView(view)
            }
            row.place(item.position, item.count, item.section)
        }
    }

    private companion object {
        const val HEADER = 0
        const val ROW = 1
        const val FOOTER = 2
        const val GAP = 3
    }
}
