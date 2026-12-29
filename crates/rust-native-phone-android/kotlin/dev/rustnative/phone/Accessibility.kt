package dev.rustnative.phone

import android.os.Bundle
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import androidx.core.view.AccessibilityDelegateCompat
import androidx.core.view.ViewCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import org.json.JSONObject

/** Apply to the actual control, not its sizing frame. Reset before the control updates. */
internal class Accessibility private constructor(
    private val root: View,
    private val target: View,
    private val settings: JSONObject?,
) {
    private val importance = root.importantForAccessibility
    private val description = target.contentDescription
    private val focusable = ViewCompat.isScreenReaderFocusable(target)
    private val delegate = ViewCompat.getAccessibilityDelegate(target)
    private val actions = mutableListOf<Int>()

    private fun install(id: Int, label: String?) {
        if (settings?.optBoolean("hidden") == true) {
            root.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
            return
        }
        if (label != null) target.contentDescription = label
        val props = settings ?: return
        val group = props.text("group")
        val titles = props.getJSONArray("actions")
        if (group != null || titles.length() > 0) {
            ViewCompat.setScreenReaderFocusable(target, true)
        }
        ViewCompat.setAccessibilityDelegate(target, Semantics(delegate ?: AccessibilityDelegateCompat(), props))
        for (index in 0 until titles.length()) {
            val title = titles.getString(index)
            val action = ViewCompat.addAccessibilityAction(target, title) { _, _ ->
                Native.input(id, Native.ACCESSIBILITY_ACTION, Native.TEXT, 0.0, title)
                true
            }
            if (action != -1) actions.add(action)
        }
    }

    fun reset() {
        for (action in actions) ViewCompat.removeAccessibilityAction(target, action)
        if (settings != null && !settings.optBoolean("hidden")) {
            ViewCompat.setAccessibilityDelegate(target, delegate)
            ViewCompat.setScreenReaderFocusable(target, focusable)
        }
        root.importantForAccessibility = importance
        target.contentDescription = description
    }

    /** Keep Material's node providers, gestures and row swipe actions intact. */
    private class Semantics(
        private val original: AccessibilityDelegateCompat,
        private val props: JSONObject,
    ) : AccessibilityDelegateCompat() {
        override fun onInitializeAccessibilityNodeInfo(host: View, info: AccessibilityNodeInfoCompat) {
            original.onInitializeAccessibilityNodeInfo(host, info)
            props.text("hint")?.let { info.hintText = it }
            props.text("value")?.let { info.stateDescription = it }
            if (props.getBoolean("header")) info.isHeading = true
            if (props.getBoolean("selected")) info.isSelected = true
            if (props.getBoolean("disabled")) info.isEnabled = false
        }

        override fun performAccessibilityAction(host: View, action: Int, args: Bundle?) =
            original.performAccessibilityAction(host, action, args)

        override fun getAccessibilityNodeProvider(host: View) = original.getAccessibilityNodeProvider(host)
        override fun sendAccessibilityEvent(host: View, eventType: Int) =
            original.sendAccessibilityEvent(host, eventType)

        override fun sendAccessibilityEventUnchecked(host: View, event: AccessibilityEvent) =
            original.sendAccessibilityEventUnchecked(host, event)

        override fun dispatchPopulateAccessibilityEvent(host: View, event: AccessibilityEvent) =
            original.dispatchPopulateAccessibilityEvent(host, event)

        override fun onPopulateAccessibilityEvent(host: View, event: AccessibilityEvent) =
            original.onPopulateAccessibilityEvent(host, event)

        override fun onInitializeAccessibilityEvent(host: View, event: AccessibilityEvent) =
            original.onInitializeAccessibilityEvent(host, event)

        override fun onRequestSendAccessibilityEvent(host: ViewGroup, child: View, event: AccessibilityEvent) =
            original.onRequestSendAccessibilityEvent(host, child, event)
    }

    companion object {
        private fun JSONObject.text(key: String) = if (isNull(key)) null else getString(key)

        fun apply(element: Element, common: JSONObject): Accessibility? {
            val label = common.text("accessibility")
            val settings = common.optJSONObject("semantics")
            val previous = element.accessibility
            if (label == null && settings == null && previous == null) return null
            val root = element.view() ?: return null
            val target = element.accessibilityTarget() ?: return null
            val next = if (label == null && settings == null) null else {
                Accessibility(root, target, settings).also { it.install(element.id, label) }
            }
            if (target.isAttachedToWindow && previous?.settings?.toString() != settings?.toString()) {
                target.sendAccessibilityEvent(AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED)
            }
            return next
        }

        fun focus(element: Element) {
            val target = element.accessibilityTarget() ?: return
            if (target.isAttachedToWindow && target.isShown) {
                target.performAccessibilityAction(AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS, null)
            }
        }
    }
}
