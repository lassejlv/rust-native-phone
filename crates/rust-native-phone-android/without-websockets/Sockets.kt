package dev.rustnative.phone

internal class Sockets {
    fun open(token: Int, url: String) = Native.reply(token, Native.SOCKET_FAILED, 3, null)
    fun send(token: Int, text: Boolean, bytes: ByteArray) = Unit
    fun close(token: Int, abort: Boolean) = Unit
    fun stop() = Unit
}
