package dev.rustnative.phone

import android.os.Handler
import android.os.Looper
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Future
import java.util.concurrent.atomic.AtomicReference

internal object Network {
    private val main = Handler(Looper.getMainLooper())
    private val active = mutableMapOf<Int, Task>()

    fun fetch(
        token: Int,
        method: String,
        url: String,
        headers: Array<String>,
        body: ByteArray,
        timeout: Int,
        stream: Boolean,
    ) {
        val task = Task(token)
        active[token] = task
        task.work = Host.NETWORK.submit {
            try {
                val address = URL(url)
                require(address.protocol == "https") { "Expected an HTTPS address" }
                val connection = address.openConnection() as HttpURLConnection
                task.connection.set(connection)
                if (Thread.currentThread().isInterrupted) return@submit
                connection.connectTimeout = timeout
                connection.readTimeout = timeout
                connection.requestMethod = method
                for (i in 0 until headers.lastIndex step 2) {
                    connection.setRequestProperty(headers[i], headers[i + 1])
                }
                if (body.isNotEmpty()) {
                    connection.doOutput = true
                    connection.outputStream.use { it.write(body) }
                }
                val status = connection.responseCode
                val fields = buildList<String> {
                    for ((name, values) in connection.headerFields) {
                        if (name == null) continue
                        for (value in values) {
                            add(name)
                            add(value)
                        }
                    }
                }.toTypedArray()
                val input = if (status >= 400) connection.errorStream else connection.inputStream
                if (stream) {
                    main.post {
                        if (active[token] === task) Native.response(token, status, fields, byteArrayOf(), null)
                    }
                    input?.use(task::readChunks)
                    task.finish { Native.reply(token, Native.DONE, 0, null) }
                } else {
                    val answer = input?.use { it.readBytes() } ?: byteArrayOf()
                    task.finish { Native.response(token, status, fields, answer, null) }
                }
            } catch (failure: Exception) {
                val reason = failure.message ?: failure.toString()
                task.finish { Native.response(token, 0, emptyArray(), byteArrayOf(), reason) }
            } finally {
                task.disconnect()
            }
        }
    }

    fun cancel(token: Int) {
        val task = active.remove(token) ?: return
        task.work.cancel(true)
        Host.NETWORK.execute(task::disconnect)
    }

    private class Task(val token: Int) {
        lateinit var work: Future<*>
        val connection = AtomicReference<HttpURLConnection>()

        fun disconnect() {
            connection.getAndSet(null)?.disconnect()
        }

        fun readChunks(input: InputStream) {
            val buffer = ByteArray(8192)
            while (!Thread.currentThread().isInterrupted) {
                val count = input.read(buffer)
                if (count < 0) return
                val bytes = buffer.copyOf(count)
                val delivered = CountDownLatch(1)
                main.post {
                    try {
                        if (active[token] === this) Native.chunk(token, bytes)
                    } finally {
                        delivered.countDown()
                    }
                }
                delivered.await()
            }
        }

        fun finish(send: () -> Unit) {
            main.post {
                if (active[token] === this) {
                    active.remove(token)
                    send()
                }
            }
        }
    }
}
