package dev.rustnative.phone

import android.content.ClipData
import android.view.DragEvent
import android.view.View
import org.json.JSONObject

internal class LocalDrag(private val view: View, private val id: Int) {
    private class Lift(val source: LocalDrag, val item: JSONObject?, val section: Int)

    var section = 0
    private var reorderable = false
    private var item: JSONObject? = null
    private var accepts: String? = null

    fun apply(props: JSONObject) {
        val options = props.optJSONObject("gestures")
        val wasDestination = reorderable || accepts != null
        accepts = options?.takeUnless { it.isNull("drop_kind") }?.getString("drop_kind")
        reorderable = props.optBoolean("reorderable")
        val reserved = view.isLongClickable
        item = if (reserved) null else options?.optJSONObject("drag")
        if (!reserved && (reorderable || item != null)) {
            view.setOnLongClickListener {
                view.startDragAndDrop(
                    ClipData.newPlainText("", ""), View.DragShadowBuilder(view),
                    Lift(this, item, section), 0,
                )
            }
        }
        if (reorderable || accepts != null) {
            view.setOnDragListener { _, event -> handle(event) }
        } else if (wasDestination) {
            view.setOnDragListener(null)
        }
    }

    private fun handle(event: DragEvent): Boolean {
        val lift = event.localState as? Lift ?: return false
        if (lift.source === this || !lift.source.view.isAttachedToWindow) return false
        if (lift.item != null) {
            val current = lift.source.item ?: return false
            if (lift.item.getString("kind") != accepts || current.getString("kind") != accepts ||
                current.getString("id") != lift.item.getString("id")
            ) {
                return false
            }
        } else if (!reorderable || !lift.source.reorderable || section != lift.section) {
            return false
        }
        if (event.action == DragEvent.ACTION_DROP) {
            val slot = if (lift.item != null) DROP else REORDER
            Native.input(id, slot, Native.NONE, lift.source.id.toUInt().toDouble(), lift.item?.toString())
        }
        return true
    }

    private companion object {
        const val DROP = 94
        const val REORDER = 95
    }
}
