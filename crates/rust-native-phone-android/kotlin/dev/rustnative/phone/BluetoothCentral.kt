@file:Suppress("DEPRECATION", "OVERRIDE_DEPRECATION")

package dev.rustnative.phone

import android.Manifest.permission
import android.annotation.SuppressLint
import android.app.Activity
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothGatt
import android.bluetooth.BluetoothGattCallback
import android.bluetooth.BluetoothGattCharacteristic as Characteristic
import android.bluetooth.BluetoothGattDescriptor as Descriptor
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothProfile
import android.bluetooth.le.BluetoothLeScanner
import android.bluetooth.le.ScanCallback
import android.bluetooth.le.ScanFilter
import android.bluetooth.le.ScanResult
import android.bluetooth.le.ScanSettings
import android.content.pm.PackageManager
import android.location.LocationManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.ParcelUuid
import java.util.UUID
import org.json.JSONArray
import org.json.JSONObject

@SuppressLint("MissingPermission")
internal class BluetoothCentral(private val activity: Activity) {
    companion object {
        const val PERMISSION = 160
        private val CCCD = UUID.fromString("00002902-0000-1000-8000-00805f9b34fb")
    }

    private class Scan(val token: Int, val service: ParcelUuid) {
        var scanner: BluetoothLeScanner? = null
        var callback: ScanCallback? = null
        val devices = mutableListOf<BluetoothDevice>()
        val results = JSONArray()
        var waiting = false
        var finished = false
    }

    private class Pending(val token: Int, val op: String, val characteristic: Characteristic, val enable: Boolean)

    private val main = Handler(Looper.getMainLooper())
    private var scan: Scan? = null
    private var connection: Int? = null
    private var gatt: BluetoothGatt? = null
    private val attributes = mutableListOf<Characteristic>()
    private val subscriptions = mutableSetOf<Characteristic>()
    private var pending: Pending? = null
    private var ready = false
    private val permissions = if (Build.VERSION.SDK_INT >= 31) {
        arrayOf(permission.BLUETOOTH_SCAN, permission.BLUETOOTH_CONNECT)
    } else {
        arrayOf(permission.ACCESS_FINE_LOCATION)
    }

    private fun granted() = permissions.all { activity.checkSelfPermission(it) == PackageManager.PERMISSION_GRANTED }

    private inline fun guarded(action: () -> Unit) {
        try {
            action()
        } catch (_: SecurityException) {
            close("Denied")
        } catch (_: RuntimeException) {
            close("Failed")
        }
    }

    fun perform(token: Int, op: String, request: JSONObject) {
        when (op) {
            "Scan" -> {
                if (connection != null || scan?.finished == false) return radioError(token, "Busy")
                scan = null
                val uuid = request.getString("service")
                val service = if (uuid.length <= 8) uuid.padStart(8, '0') + "-0000-1000-8000-00805f9b34fb" else uuid
                val next = Scan(token, ParcelUuid.fromString(service))
                scan = next
                guarded { begin(next) }
            }
            "Connect" -> {
                if (connection != null || scan?.finished == false) return radioError(token, "Busy")
                val result = scan?.takeIf { it.token == request.getInt("scan") }
                val device = result?.devices?.getOrNull(request.getInt("index"))
                    ?: return radioError(token, "Disconnected")
                scan = null
                connection = token
                guarded {
                    if (!granted()) return close("Denied")
                    gatt = device.connectGatt(activity, false, callbacks, BluetoothDevice.TRANSPORT_LE)
                    if (gatt == null) return close("Failed")
                    main.postDelayed({ if (connection == token && !ready) close("Timeout") }, 20_000)
                }
            }
            else -> transact(token, op, request)
        }
    }

    private fun begin(next: Scan) {
        val packages = activity.packageManager
        if (!packages.hasSystemFeature(PackageManager.FEATURE_BLUETOOTH_LE)) return close("Unavailable")
        val declared = packages.getPackageInfo(activity.packageName, PackageManager.GET_PERMISSIONS)
            .requestedPermissions.orEmpty()
        if (!permissions.all { it in declared }) return close("Unavailable")
        if (Build.VERSION.SDK_INT < 31 &&
            (permission.BLUETOOTH !in declared || permission.BLUETOOTH_ADMIN !in declared)
        ) return close("Unavailable")
        if (!granted()) {
            next.waiting = true
            activity.requestPermissions(permissions, PERMISSION)
        } else {
            scan(next)
        }
    }

    fun decided(resumed: Boolean, allowed: Boolean) {
        val next = scan?.takeIf { it.waiting } ?: return
        next.waiting = false
        if (!allowed || !granted()) return close("Denied")
        if (resumed) guarded { scan(next) }
    }

    fun resume() {
        val next = scan ?: return
        if (!next.finished && !next.waiting && next.scanner == null) guarded { scan(next) }
    }

    private fun scan(next: Scan) {
        val adapter = activity.getSystemService(BluetoothManager::class.java)?.adapter ?: return close("Unavailable")
        if (!adapter.isEnabled) return close("Disabled")
        if (Build.VERSION.SDK_INT < 31 &&
            activity.getSystemService(LocationManager::class.java)?.isLocationEnabled != true
        ) return close("Disabled")
        val scanner = adapter.bluetoothLeScanner ?: return close("Unavailable")
        val callback = object : ScanCallback() {
            override fun onScanResult(callbackType: Int, result: ScanResult) {
                main.post {
                    if (scan !== next || next.finished || result.device in next.devices || next.devices.size >= 64) return@post
                    next.results.put(JSONObject().put("scan", next.token.toUInt().toLong())
                        .put("index", next.devices.size).put("rssi", result.rssi)
                        .put("name", result.scanRecord?.deviceName))
                    next.devices.add(result.device)
                }
            }

            override fun onScanFailed(errorCode: Int) {
                main.post { if (scan === next && !next.finished) close("Failed") }
            }
        }
        next.scanner = scanner
        next.callback = callback
        val filter = ScanFilter.Builder().setServiceUuid(next.service).build()
        scanner.startScan(listOf(filter), ScanSettings.Builder().build(), callback)
        main.postDelayed({
            if (scan === next && !next.finished) guarded {
                if (!adapter.isEnabled) return@guarded close("Disabled")
                scanner.stopScan(callback)
                next.finished = true
                next.scanner = null
                next.callback = null
                radioSuccess(next.token, JSONObject().put("Devices", next.results))
            }
        }, 5_000)
    }

    fun close(reason: String) {
        val search = scan
        val client = gatt
        val owner = connection
        val operation = pending
        scan = null
        connection = null
        gatt = null
        pending = null
        ready = false
        attributes.clear()
        subscriptions.clear()
        main.removeCallbacksAndMessages(null)
        search?.callback?.let { runCatching { search.scanner?.stopScan(it) } }
        runCatching { client?.disconnect() }
        runCatching { client?.close() }
        if (search != null && !search.finished) radioError(search.token, reason)
        if (operation != null) radioError(operation.token, reason)
        if (owner != null) radioError(owner, reason)
    }

    private fun Characteristic.has(mask: Int) = properties and mask != 0
    private fun Characteristic.notifiable() = has(Characteristic.PROPERTY_NOTIFY or Characteristic.PROPERTY_INDICATE)

    private fun transact(token: Int, op: String, request: JSONObject) {
        val attribute = request.getJSONObject("attribute")
        val client = gatt
        if (client == null || !ready || connection != attribute.getInt("connection")) return radioError(token, "Disconnected")
        if (pending != null) return radioError(token, "Busy")
        val c = attributes.getOrNull(attribute.getInt("index")) ?: return radioError(token, "Invalid")
        val operation = Pending(token, op, c, request.optBoolean("enabled"))
        pending = operation
        guarded {
            val started = when (op) {
                "Read" -> {
                    if (!c.has(Characteristic.PROPERTY_READ) || c in subscriptions) return complete("Unsupported")
                    client.readCharacteristic(c)
                }
                "Write" -> {
                    if (!c.has(Characteristic.PROPERTY_WRITE)) return complete("Unsupported")
                    val value = request.getJSONArray("value").bytes()
                    if (Build.VERSION.SDK_INT >= 33) {
                        client.writeCharacteristic(c, value, Characteristic.WRITE_TYPE_DEFAULT) == BluetoothGatt.GATT_SUCCESS
                    } else {
                        c.writeType = Characteristic.WRITE_TYPE_DEFAULT
                        c.value = value
                        client.writeCharacteristic(c)
                    }
                }
                else -> {
                    val descriptor = c.getDescriptor(CCCD) ?: return complete("Unsupported")
                    if (!c.notifiable()) return complete("Unsupported")
                    val value = when {
                        !operation.enable -> Descriptor.DISABLE_NOTIFICATION_VALUE
                        c.has(Characteristic.PROPERTY_NOTIFY) -> Descriptor.ENABLE_NOTIFICATION_VALUE
                        else -> Descriptor.ENABLE_INDICATION_VALUE
                    }
                    if (!client.setCharacteristicNotification(c, operation.enable)) return complete("Failed")
                    if (Build.VERSION.SDK_INT >= 33) {
                        client.writeDescriptor(descriptor, value) == BluetoothGatt.GATT_SUCCESS
                    } else {
                        descriptor.value = value
                        client.writeDescriptor(descriptor)
                    }
                }
            }
            if (!started) return complete("Failed")
            main.postDelayed({ if (pending === operation) close("Timeout") }, 15_000)
        }
    }

    private fun complete(error: String?, value: ByteArray? = null) {
        val operation = pending ?: return
        pending = null
        val c = operation.characteristic
        if (operation.op == "Subscribe") {
            if (error != null) {
                runCatching { gatt?.setCharacteristicNotification(c, c in subscriptions) }
            } else if (operation.enable) {
                subscriptions.add(c)
            } else {
                subscriptions.remove(c)
            }
        }
        when {
            error != null -> radioError(operation.token, error)
            value != null -> radioSuccess(operation.token, JSONObject().put("Value", radioBytes(value)))
            else -> radioSuccess(operation.token, "Done")
        }
    }

    private fun attribute(index: Int) = JSONObject().put("connection", connection!!.toUInt().toLong()).put("index", index)

    private fun event(kind: String, data: Any) {
        radioSuccess(connection!!, JSONObject().put("Bluetooth", JSONObject().put(kind, data)))
    }

    private val callbacks = object : BluetoothGattCallback() {
        private fun dispatch(client: BluetoothGatt, action: () -> Unit) {
            main.post { if (client === gatt) guarded(action) }
        }

        override fun onConnectionStateChange(client: BluetoothGatt, status: Int, state: Int) {
            dispatch(client) {
                if (status != BluetoothGatt.GATT_SUCCESS || state == BluetoothProfile.STATE_DISCONNECTED) {
                    close("Disconnected")
                } else if (state == BluetoothProfile.STATE_CONNECTED && !client.discoverServices()) {
                    close("Failed")
                }
            }
        }

        override fun onServiceChanged(client: BluetoothGatt) {
            dispatch(client) { close("Disconnected") }
        }

        override fun onServicesDiscovered(client: BluetoothGatt, status: Int) {
            dispatch(client) {
                if (status != BluetoothGatt.GATT_SUCCESS || ready) return@dispatch close("Failed")
                val services = JSONArray()
                for (service in client.services) {
                    val characteristics = JSONArray()
                    for (c in service.characteristics) {
                        characteristics.put(JSONObject().put("attribute", attribute(attributes.size))
                            .put("uuid", c.uuid.toString()).put("readable", c.has(Characteristic.PROPERTY_READ))
                            .put("writable", c.has(Characteristic.PROPERTY_WRITE)).put("notifiable", c.notifiable()))
                        attributes.add(c)
                    }
                    services.put(JSONObject().put("uuid", service.uuid.toString()).put("characteristics", characteristics))
                }
                ready = true
                event("Connected", services)
            }
        }

        private fun finish(client: BluetoothGatt, c: Characteristic, op: String, status: Int, value: ByteArray? = null) {
            dispatch(client) {
                if (pending?.op != op || pending?.characteristic !== c) return@dispatch
                val ok = status == BluetoothGatt.GATT_SUCCESS && (op != "Read" || value != null)
                complete(if (ok) null else "Failed", value)
            }
        }

        override fun onCharacteristicRead(client: BluetoothGatt, c: Characteristic, value: ByteArray, status: Int) {
            finish(client, c, "Read", status, value)
        }

        override fun onCharacteristicRead(client: BluetoothGatt, c: Characteristic, status: Int) {
            finish(client, c, "Read", status, c.value?.clone())
        }

        override fun onCharacteristicWrite(client: BluetoothGatt, c: Characteristic, status: Int) {
            finish(client, c, "Write", status)
        }

        override fun onDescriptorWrite(client: BluetoothGatt, descriptor: Descriptor, status: Int) {
            if (descriptor.uuid == CCCD) finish(client, descriptor.characteristic, "Subscribe", status)
        }

        override fun onCharacteristicChanged(client: BluetoothGatt, c: Characteristic, value: ByteArray) {
            dispatch(client) {
                if (c in subscriptions) {
                    event("Notification", JSONArray().put(attribute(attributes.indexOf(c))).put(radioBytes(value)))
                }
            }
        }

        override fun onCharacteristicChanged(client: BluetoothGatt, c: Characteristic) {
            c.value?.clone()?.let { onCharacteristicChanged(client, c, it) }
        }
    }
}
