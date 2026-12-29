package dev.rustnative.phone

import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.DialogInterface
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.SparseArray
import android.view.View
import android.view.ViewGroup.LayoutParams
import android.widget.Toast
import androidx.activity.OnBackPressedCallback
import androidx.appcompat.app.AlertDialog
import androidx.appcompat.app.AppCompatActivity
import androidx.appcompat.app.AppCompatDelegate
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import com.google.android.material.dialog.MaterialAlertDialogBuilder
import java.io.InputStream
import java.util.Locale
import java.util.concurrent.Executors
import org.json.JSONObject

/** Rust calls these methods by their JVM names. Keep JNI entry points public on this internal class. */
internal class Host(private val activity: AppCompatActivity) {
    companion object {
        private const val ROOT = 1
        private val main = Handler(Looper.getMainLooper())
        val NETWORK = Executors.newCachedThreadPool()

        fun read(input: InputStream): ByteArray = input.use { it.readBytes() }
    }

    private val elements = SparseArray<Element>()
    private val sockets = Sockets()
    private val locationService = lazy { Locations(activity) }
    private val locations by locationService
    private val biometricService = lazy { Biometrics(activity) }
    val radios = Radios(activity)
    private val changedLists = linkedSetOf<ListElement>()
    private val sheets = linkedSetOf<Presentation>()
    private val dialogs = mutableListOf<AlertDialog>()
    private val back = object : OnBackPressedCallback(false) {
        override fun handleOnBackPressed() {
            backTarget()?.goBack()
        }
    }

    var titleWeight: String? = null
        private set

    init {
        activity.onBackPressedDispatcher.addCallback(activity, back)
    }

    fun context(): Context = activity
    fun activity(): AppCompatActivity = activity
    operator fun get(id: Int): Element? = elements[id]

    /** Unlike View.isShown, this also works before Android attaches the activity's window. */
    fun isOpen(view: View): Boolean {
        val root = elements[ROOT]?.view() ?: return false
        var part = view
        while (part.visibility == View.VISIBLE) {
            if (part === root) return true
            part = part.parent as? View ?: return false
        }
        return false
    }

    private fun backTarget(): NavigationElement? {
        for (i in elements.size() - 1 downTo 0) {
            val element = elements.valueAt(i)
            if (element is NavigationElement && element.canGoBack()) return element
        }
        return null
    }

    fun configure(weight: String) {
        titleWeight = weight
    }

    fun appearance(mode: String) {
        val night = when (mode) {
            "dark" -> AppCompatDelegate.MODE_NIGHT_YES
            "light" -> AppCompatDelegate.MODE_NIGHT_NO
            else -> AppCompatDelegate.MODE_NIGHT_FOLLOW_SYSTEM
        }
        main.post { AppCompatDelegate.setDefaultNightMode(night) }
    }

    fun create(id: Int, props: String, inRow: Boolean) {
        val node = JSONObject(props)
        val kind = node.getJSONObject("element").getString("kind")
        val element = when (kind) {
            "root", "tab" -> PageElement(this, id)
            "column", "row" -> StackElement(this, id, kind == "row")
            "layers" -> LayersElement(this, id)
            "drag_sheet" -> DragSheetElement(this, id)
            "map" -> mapElement(this, id)
            "media" -> MediaElement(this, id, node.getJSONObject("element"))
            "scroll", "horizontal_scroll" -> ScrollElement(this, id, kind == "horizontal_scroll")
            "grid" -> GridElement(this, id)
            "list" -> ListElement(this, id)
            "section" -> SectionElement(this, id)
            "list_row" -> RowElement(this, id)
            "navigation" -> NavigationElement(this, id)
            "split" -> SplitElement(this, id)
            "screen" -> ScreenElement(this, id)
            "action" -> ActionElement(this, id)
            "tabs" -> TabsElement(this, id)
            "sheet" -> if (node.getJSONObject("element").getBoolean("full_screen")) {
                CoverElement(this, id)
            } else SheetElement(this, id)
            else -> ControlElement.create(this, id, kind, inRow)
        }
        elements.put(id, element)
        if (id == ROOT) {
            val page = (element as PageElement).page
            page.windowObserver = WindowObserver(activity, page)
            activity.setContentView(
                page,
                LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT),
            )
        }
        applyNode(element, node)
    }

    private fun applyNode(element: Element, node: JSONObject) {
        element.accessibility?.reset()
        element.applyCommon(node.getJSONObject("common"))
        if (element is ScreenElement) element.setBarHidden(node.optBoolean("navigation_bar_hidden"))
        element.apply(node.getJSONObject("element"))
        element.accessibility = Accessibility.apply(element, node.getJSONObject("common"))
        element.applyMotion(node.getJSONObject("common").optJSONObject("motion"))
    }

    fun update(id: Int, props: String, parent: Int) {
        val element = elements[id] ?: return
        applyNode(element, JSONObject(props))
        val container = elements[parent]
        when {
            element is PageElement && container is TabsElement -> container.show()
            element is SectionElement && container is ListElement -> changedLists.add(container)
            element is Presentation -> element.show()
        }
    }

    fun children(id: Int, ids: IntArray) {
        val element = elements[id] ?: return
        val shown = ArrayList<Element>(ids.size)
        for (child in ids) {
            val found = elements[child] ?: continue
            if (found is MediaElement && found.view() == null) continue
            if (found is Presentation) sheets.add(found) else shown.add(found)
        }
        element.setChildren(shown)
    }

    fun sections(id: Int, flat: IntArray) {
        val list = elements[id] as? ListElement ?: return
        list.setSections(flat)
        changedLists.add(list)
    }

    fun attach(id: Int, view: View) {
        (elements[id] as? ControlElement.PlainControl)?.fill(view)
    }

    fun nativeView(id: Int): View? = (elements[id]?.view() as? android.widget.FrameLayout)?.getChildAt(0)

    fun remove(id: Int) {
        val element = elements[id] ?: return
        elements.remove(id)
        element.stopMotion()
        element.close()
        when (element) {
            is ListElement -> changedLists.remove(element)
            is Presentation -> sheets.remove(element)
        }
    }

    fun commit() {
        val lists = changedLists.toList()
        changedLists.clear()
        lists.forEach { it.commit() }
        sheets.forEach { it.show() }
        back.isEnabled = backTarget() != null
    }

    fun focus(id: Int) {
        val element = elements[id] ?: return
        element.view()?.post(element::focus)
    }

    fun accessibilityFocus(id: Int) {
        val element = elements[id] ?: return
        main.post {
            if (elements[id] === element) Accessibility.focus(element)
        }
    }

    @Suppress("DEPRECATION")
    fun announce(text: String) {
        activity.window.decorView.announceForAccessibility(text)
    }

    fun media(id: Int, command: Int, millis: Long) {
        (elements[id] as? MediaElement)?.control(command, millis)
    }

    fun scrollTo(container: Int, child: Int) {
        when (val element = elements[container]) {
            is ScrollElement -> elements[child]?.view()?.let(element::reveal)
            is ListElement -> element.reveal(child)
        }
    }

    /** The activity is going away. The app's state lives on in Rust. */
    fun close() {
        WorkDelivery.detach(this)
        sockets.stop()
        if (biometricService.isInitialized()) biometricService.value.close()
        radios.stop()
        if (locationService.isInitialized()) locations.close()
        for (i in 0 until elements.size()) elements.valueAt(i).stopMotion()
        sheets.forEach { it.close() }
        for (dialog in dialogs.toList()) {
            dialog.setOnCancelListener(null)
            dialog.dismiss()
        }
    }

    fun wake() {
        main.post(WorkDelivery::wake)
    }

    fun socketOpen(token: Int, url: String) = sockets.open(token, url)
    fun socketSend(token: Int, text: Boolean, bytes: ByteArray) = sockets.send(token, text, bytes)
    fun socketClose(token: Int, abort: Boolean) = sockets.close(token, abort)
    fun refreshJob(delay: Long): Int = RefreshService.request(activity, delay)

    fun dialog(token: Int, props: String) {
        val dialog = JSONObject(props)
        val choices = dialog.getJSONArray("choices")
        val count = choices.length()
        fun title(index: Int) = choices.getJSONObject(index).getString("title")
        fun pick(index: Int) = Native.reply(token, Native.PICKED, index, null)
        val builder = MaterialAlertDialogBuilder(activity).setTitle(dialog.getString("title"))
        val message = dialog.getString("message")
        if (message.isNotEmpty()) builder.setMessage(message)
        val cancel = dialog.getString("cancel")
        if (count == 0) {
            builder.setPositiveButton(cancel) { shown, _ -> shown.cancel() }
        } else {
            builder.setNegativeButton(cancel) { shown, _ -> shown.cancel() }
            if (count <= 2) {
                builder.setPositiveButton(title(0)) { _, _ -> pick(0) }
                if (count == 2) builder.setNeutralButton(title(1)) { _, _ -> pick(1) }
            } else {
                builder.setItems(Array(count, ::title)) { _, which -> pick(which) }
            }
        }
        val shown = builder.create()
        dialogs.add(shown)
        shown.setOnCancelListener { Native.reply(token, Native.CANCELLED, 0, null) }
        shown.setOnDismissListener { dialogs.remove(shown) }
        shown.show()
        if (count in 1..2) {
            for (index in 0 until count) {
                if (choices.getJSONObject(index).optString("role") != "destructive") continue
                val button = if (index == 0) DialogInterface.BUTTON_POSITIVE else DialogInterface.BUTTON_NEUTRAL
                shown.getButton(button).setTextColor(Palette.color(activity, "destructive"))
            }
        }
    }

    fun haptic(kind: String) {
        Haptics.play(activity.window.decorView, kind)
    }

    private fun clipboard() = activity.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager

    fun copy(text: String) {
        clipboard().setPrimaryClip(ClipData.newPlainText(null, text))
    }

    fun paste(): String? {
        val clip = clipboard().primaryClip ?: return null
        if (clip.itemCount == 0) return null
        return clip.getItemAt(0).coerceToText(activity)?.toString()
    }

    fun openUrl(url: String): Boolean = try {
        activity.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
        true
    } catch (_: ActivityNotFoundException) {
        false
    } catch (_: SecurityException) {
        false
    }

    fun openWebPage(url: String): Boolean = Account.openPage(activity, url)

    fun store(token: Int, request: String) = Purchases.perform(activity, token, request)

    fun browserSignIn(token: Int, url: String, redirect: String) =
        Account.browser(activity, token, url, redirect)

    fun googleSignIn(token: Int, clientId: String, nonce: String) =
        Account.google(activity, token, clientId, nonce)

    fun share(text: String) {
        val send = Intent(Intent.ACTION_SEND).apply {
            type = "text/plain"
            putExtra(Intent.EXTRA_TEXT, text)
        }
        activity.startActivity(Intent.createChooser(send, null))
    }

    fun notificationPermission(token: Int, request: Boolean) {
        Notifications.permission(activity, token, request)
    }

    fun registerPush(atLaunch: Boolean) {
        val provider = activity.application as? PushProvider
        if (Notifications.permission(activity) != "authorized") {
            if (!atLaunch) Native.push("not_authorized", "")
        } else if (provider == null) {
            Native.push("not_configured", "")
        } else {
            provider.registerPush()
        }
    }

    fun notify(token: Int, props: String, time: Long) {
        Notifications.show(activity, token, props, time)
    }

    fun cancelNotification(id: String) {
        Notifications.cancel(activity, id)
    }

    fun ongoingProgress(id: String): Int = Ongoing.progress(activity, id)

    fun pickDocuments(token: Int, types: Array<String>, multiple: Boolean) {
        Documents.pick(activity, token, types, multiple)
    }

    fun exportDocument(token: Int, name: String, mime: String, bytes: ByteArray) {
        Documents.export(activity, token, name, mime, bytes)
    }

    fun pickPhoto(token: Int) {
        Photos.pick(activity, token)
    }

    fun takePhoto(token: Int) {
        Photos.take(activity, token)
    }

    fun localAuthentication(token: Int, credential: Boolean, reason: String?) =
        biometricService.value.request(token, credential, reason)

    fun cancelAuthentication(token: Int) = biometricService.value.cancel(token)

    fun locationPermission(token: Int) = locations.permission(token)
    fun radio(token: Int, request: String) = radios.perform(token, JSONObject(request))
    fun backgroundLocation(token: Int, props: String) = BackgroundLocation.perform(activity, token, props)
    fun location(token: Int, timeout: Long) = locations.once(token, timeout)
    fun watchLocation(enabled: Boolean) = locations.watch(enabled)
    fun locationDecided(request: Int) {
        if (locationService.isInitialized()) locations.decided(request)
    }

    fun folder(): String = activity.filesDir.path

    fun after(token: Int, delay: Long) {
        main.postDelayed({ Native.reply(token, Native.DONE, 0, null) }, delay)
    }

    fun hideKeyboard() {
        val focused = activity.currentFocus
        if (focused != null) {
            ControlElement.hideKeyboard(focused)
        } else {
            WindowCompat.getInsetsController(activity.window, activity.window.decorView)
                .hide(WindowInsetsCompat.Type.ime())
        }
    }

    fun toast(text: String) {
        Toast.makeText(activity, text, Toast.LENGTH_SHORT).show()
    }

    fun fetch(
        token: Int,
        method: String,
        url: String,
        headers: Array<String>,
        body: ByteArray,
        timeout: Int,
        stream: Boolean,
    ) = Network.fetch(token, method, url, headers, body, timeout, stream)

    fun cancelRequest(token: Int) = Network.cancel(token)

    private fun preferences() = activity.getSharedPreferences("app", Context.MODE_PRIVATE)

    fun readPreference(key: String): String? = Account.preference(preferences().all[key])

    fun load(key: String): String? = preferences().getString(key, null)

    fun save(key: String, value: String) {
        preferences().edit().putString(key, value).apply()
    }

    fun forget(key: String) {
        preferences().edit().remove(key).apply()
    }

    fun loadSecret(key: String): String? = Secrets.load(activity, key)
    fun saveSecret(key: String, value: String) = Secrets.save(activity, key, value)
    fun forgetSecret(key: String) = Secrets.forget(activity, key)

    fun device(part: Int): String = when (part) {
        0 -> Build.VERSION.RELEASE
        1 -> Build.MODEL
        2 -> Locale.getDefault().toLanguageTag()
        else -> Haptics.isAvailable(activity).toString()
    }
}
