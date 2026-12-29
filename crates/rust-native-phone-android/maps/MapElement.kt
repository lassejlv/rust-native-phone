package dev.rustnative.phone

import android.animation.ValueAnimator
import android.location.Location
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.widget.FrameLayout
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import org.json.JSONArray
import org.json.JSONObject
import org.maplibre.android.MapLibre
import org.maplibre.android.camera.CameraUpdate
import org.maplibre.android.camera.CameraUpdateFactory
import org.maplibre.android.geometry.LatLng
import org.maplibre.android.geometry.LatLngBounds
import org.maplibre.android.location.LocationComponentActivationOptions
import org.maplibre.android.location.modes.CameraMode
import org.maplibre.android.maps.MapLibreMap
import org.maplibre.android.maps.MapLibreMapOptions
import org.maplibre.android.maps.MapView
import org.maplibre.android.maps.Style
import org.maplibre.android.style.layers.LineLayer
import org.maplibre.android.style.layers.PropertyFactory
import org.maplibre.android.style.sources.GeoJsonSource
import org.maplibre.geojson.LineString
import org.maplibre.geojson.Point

internal fun mapElement(host: Host, id: Int): Element = MapElement(host, id)

private fun JSONObject.position() = LatLng(
    getDouble("latitude").coerceIn(-85.05112878, 85.05112878),
    getDouble("longitude"),
)

private fun JSONArray.positions() = List(length()) { getJSONObject(it).position() }

private class MapElement(host: Host, id: Int) : Element(host, id), DefaultLifecycleObserver {
    private val context = host.context()
    private val frame = FrameLayout(context)
    private val surface: MapView
    private var map: MapLibreMap? = null
    private var style: Style? = null
    private var styleUrl: String? = null
    private var lineKey: String? = null
    private var lineCount = 0
    private var cameraKey: String? = null
    private var trackingKey: String? = null
    private var props: JSONObject? = null
    private var markers = emptyList<Element>()
    private val markerLayout = View.OnLayoutChangeListener { _, _, _, _, _, _, _, _, _ -> placeMarkers() }
    private var positions = emptyList<LatLng>()
    private var closed = false
    private var resumed = false
    private var started = false

    init {
        MapLibre.getInstance(context)
        val options = MapLibreMapOptions.createFromAttributes(context).textureMode(true)
        surface = MapView(context, options)
        frame.addView(surface, MATCH_PARENT, MATCH_PARENT)
        surface.onCreate(null)
        host.activity().lifecycle.addObserver(this)
        surface.setOnTouchListener { view, event ->
            val gestures = props?.optJSONObject("gesture_options")
            if ((event.actionMasked == MotionEvent.ACTION_DOWN && gestures?.optBoolean("pan") == true) ||
                (event.actionMasked == MotionEvent.ACTION_POINTER_DOWN && props?.optBoolean("gestures") == true)) {
                view.parent.requestDisallowInterceptTouchEvent(true)
            }
            false
        }
        surface.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ ->
            surface.post { syncCamera() }
        }
        surface.getMapAsync { ready ->
            if (!closed) {
                map = ready
                ready.addOnCameraMoveListener { placeMarkers() }
                ready.addOnCameraIdleListener { placeMarkers() }
                sync()
            }
        }
    }

    override fun view() = frame

    override fun apply(props: JSONObject) {
        this.props = props
        positions = props.getJSONArray("markers").positions()
        sync()
    }

    override fun setChildren(children: List<Element>) {
        markers.forEach {
            it.view()?.let { marker ->
                marker.removeOnLayoutChangeListener(markerLayout)
                frame.removeView(marker)
            }
        }
        markers = children
        for (child in children) {
            val marker = checkNotNull(child.view())
            marker.addOnLayoutChangeListener(markerLayout)
            frame.addView(marker, FrameLayout.LayoutParams(child.width, child.height, Gravity.TOP or Gravity.LEFT))
        }
        placeMarkers()
    }

    private fun placeMarkers() {
        markers.forEachIndexed { index, element ->
            val marker = element.view() ?: return@forEachIndexed
            val point = positions.getOrNull(index)?.let { map?.projection?.toScreenLocation(it) }
            if (point == null || !point.x.isFinite() || !point.y.isFinite()) {
                marker.visibility = View.INVISIBLE
            } else {
                marker.visibility = View.VISIBLE
                marker.translationX = point.x - marker.width * 0.5f
                val bottom = props?.getJSONArray("marker_anchors")?.optString(index) == "bottom"
                marker.translationY = point.y - marker.height * (if (bottom) 1f else 0.5f)
            }
        }
    }

    private fun sync() {
        val ready = map ?: return
        val node = props ?: return
        val gestures = node.getJSONObject("gesture_options")
        ready.uiSettings.apply {
            isScrollGesturesEnabled = gestures.getBoolean("pan")
            isZoomGesturesEnabled = gestures.getBoolean("zoom")
            isQuickZoomGesturesEnabled = isZoomGesturesEnabled
            isDoubleTapGesturesEnabled = isZoomGesturesEnabled
            isRotateGesturesEnabled = gestures.getBoolean("rotate")
            isTiltGesturesEnabled = gestures.getBoolean("pitch")
            isCompassEnabled = node.getBoolean("shows_compass")
        }
        val url = node.getJSONObject("style").getString("url")
        if (url != styleUrl) {
            styleUrl = url
            style = null
            lineKey = null
            lineCount = 0
            ready.setStyle(url) { loaded ->
                if (!closed && styleUrl == url) {
                    style = loaded
                    syncLines()
                    syncPosition()
                    syncCamera()
                }
            }
        }
        syncLines()
        syncPosition()
        syncCamera()
        placeMarkers()
    }

    private fun syncPosition() {
        val component = map?.locationComponent ?: return
        val point = props?.optJSONObject("user_position")?.position()
        val tracking = props?.optJSONObject("camera")?.takeIf { it.optString("mode") == "track" && point != null }
        if (trackingKey != null && tracking == null) {
            component.cameraMode = CameraMode.NONE
            trackingKey = null
        }
        if (point == null) {
            if (component.isLocationComponentActivated && component.isLocationComponentEnabled) {
                component.isLocationComponentEnabled = false
            }
            return
        }
        val loaded = style ?: return
        if (!component.isLocationComponentActivated) {
            component.activateLocationComponent(
                LocationComponentActivationOptions.builder(context, loaded)
                    .useDefaultLocationEngine(false)
                    .build()
            )
        }
        if (!component.isLocationComponentEnabled) component.isLocationComponentEnabled = true
        component.forceLocationUpdate(Location("app").apply {
            latitude = point.latitude
            longitude = point.longitude
            time = System.currentTimeMillis()
        })
        if (tracking != null && trackingKey != tracking.toString()) {
            val mode = if (tracking.getBoolean("heading")) CameraMode.TRACKING_COMPASS else CameraMode.TRACKING
            val duration = if (ValueAnimator.areAnimatorsEnabled()) 350L else 1L
            component.setCameraMode(mode, duration, 15.0, null, null, null)
            trackingKey = tracking.toString()
        }
    }

    private fun syncLines() {
        val loaded = style ?: return
        val lines = props?.getJSONArray("lines") ?: return
        val key = lines.toString()
        if (lineKey == key) return
        lineKey = key
        repeat(lineCount) {
            loaded.removeLayer("rnp-line-$it")
            loaded.removeSource("rnp-path-$it")
        }
        lineCount = lines.length()
        repeat(lineCount) { index ->
            val line = lines.getJSONObject(index)
            val points = line.getJSONArray("points").positions().map { Point.fromLngLat(it.longitude, it.latitude) }
            val width = line.getDouble("width").toFloat()
            val source = "rnp-path-$index"
            loaded.addSource(GeoJsonSource(source, LineString.fromLngLats(points)))
            val layer = LineLayer("rnp-line-$index", source).withProperties(
                PropertyFactory.lineColor(Palette.color(context, line.getString("color"))),
                PropertyFactory.lineWidth(width),
            )
            val dashes = line.getJSONArray("dashes")
            if (dashes.length() > 0) {
                val pattern = Array(dashes.length()) { dashes.getDouble(it).toFloat() / width }
                layer.withProperties(PropertyFactory.lineDasharray(pattern))
            }
            loaded.addLayer(layer)
        }
    }

    private fun syncCamera() {
        val ready = map ?: return
        if (surface.width == 0 || surface.height == 0) return
        val node = props ?: return
        val camera = node.optJSONObject("camera") ?: run { cameraKey = null; return }
        if (camera.getString("mode") == "track") {
            cameraKey = null
            return
        }
        val follows = camera.getString("mode") == "follow"
        val target = if (follows) node.optJSONObject("user_position") ?: return else camera
        val size = "${surface.width}x${surface.height}:"
        val key = "$size$target"
        if (key == cameraKey) return
        val update = if (follows) CameraUpdateFactory.newLatLngZoom(target.position(), 15.0)
                     else fit(target) ?: return
        val animate = cameraKey?.startsWith(size) == true && ValueAnimator.areAnimatorsEnabled()
        cameraKey = key
        if (animate) ready.easeCamera(update, 350) else ready.moveCamera(update)
    }

    private fun fit(camera: JSONObject): CameraUpdate? {
        val points = camera.getJSONArray("points").positions()
        if (points.isEmpty()) return null
        val north = points.maxOf { it.latitude }
        val south = points.minOf { it.latitude }
        val east = points.maxOf { it.longitude }
        val west = points.minOf { it.longitude }
        val latitude = (0.003 - (north - south)).coerceAtLeast(0.0) / 2
        val longitude = (0.006 - (east - west)).coerceAtLeast(0.0) / 2
        val bounds = LatLngBounds.from(north + latitude, east + longitude, south - latitude, west - longitude)
        val insets = camera.getJSONObject("insets")
        fun edge(name: String, side: Int) =
            Palette.dp(context, insets.getDouble(name)).coerceIn(0, (side * 0.49).toInt())
        val rtl = frame.layoutDirection == View.LAYOUT_DIRECTION_RTL
        return CameraUpdateFactory.newLatLngBounds(
            bounds,
            edge(if (rtl) "end" else "start", surface.width), edge("top", surface.height),
            edge(if (rtl) "start" else "end", surface.width), edge("bottom", surface.height),
        )
    }

    override fun onStart(owner: LifecycleOwner) {
        surface.onStart()
        started = true
    }

    override fun onResume(owner: LifecycleOwner) {
        surface.onResume()
        resumed = true
    }

    override fun onPause(owner: LifecycleOwner) {
        if (resumed) surface.onPause()
        resumed = false
    }

    override fun onStop(owner: LifecycleOwner) {
        if (started) surface.onStop()
        started = false
    }

    override fun onDestroy(owner: LifecycleOwner) = close()

    override fun close() {
        if (closed) return
        closed = true
        map = null
        style = null
        val activity = host.activity()
        activity.lifecycle.removeObserver(this)
        onPause(activity)
        onStop(activity)
        surface.onDestroy()
    }
}
