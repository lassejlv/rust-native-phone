package dev.rustnative.phone

import android.os.Handler
import android.os.Looper
import java.util.concurrent.CountDownLatch
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okio.ByteString
import okio.ByteString.Companion.toByteString

internal class Sockets {
    companion object {
        private const val LIMIT = 1024 * 1024
        private const val CONNECTION = 0
        private const val SEND = 1
        private const val TOO_LARGE = 2
        private val client by lazy {
            OkHttpClient.Builder().followRedirects(false).followSslRedirects(false).build()
        }
    }

    private val main = Handler(Looper.getMainLooper())
    private val sockets = mutableMapOf<Int, WebSocket>()

    fun open(token: Int, url: String) {
        try {
            val request = Request.Builder().url(url).build()
            require(request.isHttps)
            sockets[token] = client.newWebSocket(request, Listener(token))
        } catch (_: RuntimeException) {
            Native.reply(token, Native.SOCKET_FAILED, CONNECTION, null)
        }
    }

    fun send(token: Int, text: Boolean, bytes: ByteArray) {
        val socket = sockets[token] ?: return
        val accepted = if (text) socket.send(bytes.decodeToString()) else socket.send(bytes.toByteString())
        if (!accepted) fail(token, SEND)
    }

    fun close(token: Int, abort: Boolean) {
        if (abort) {
            sockets.remove(token)?.cancel()
        } else {
            sockets[token]?.close(1000, null)
        }
    }

    fun stop() {
        for (token in sockets.keys.toList()) fail(token, CONNECTION)
    }

    private fun fail(token: Int, cause: Int) {
        val socket = sockets.remove(token) ?: return
        socket.cancel()
        WorkDelivery.send { Native.reply(token, Native.SOCKET_FAILED, cause, null) }
    }

    private inner class Listener(private val token: Int) : WebSocketListener() {
        override fun onOpen(webSocket: WebSocket, response: Response) {
            main.post {
                if (sockets[token] === webSocket) Native.reply(token, Native.SOCKET_OPEN, 0, null)
            }
        }

        override fun onMessage(webSocket: WebSocket, text: String) {
            val size = if (text.length > LIMIT) text.length else text.toByteArray().size
            deliver(size) { Native.reply(token, Native.SOCKET_TEXT, 0, text) }
        }

        override fun onMessage(webSocket: WebSocket, bytes: ByteString) {
            deliver(bytes.size) { Native.socketBytes(token, bytes.toByteArray()) }
        }

        private fun deliver(size: Int, receive: () -> Unit) {
            val delivered = CountDownLatch(1)
            main.post {
                try {
                    if (size > LIMIT) fail(token, TOO_LARGE)
                    else if (token in sockets) receive()
                } finally {
                    delivered.countDown()
                }
            }
            delivered.await()
        }

        override fun onClosing(webSocket: WebSocket, code: Int, reason: String) {
            webSocket.close(1000, null)
        }

        override fun onClosed(webSocket: WebSocket, code: Int, reason: String) {
            main.post {
                if (sockets.remove(token) != null) Native.reply(token, Native.SOCKET_CLOSED, code, reason)
            }
        }

        override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
            main.post { fail(token, CONNECTION) }
        }
    }
}
