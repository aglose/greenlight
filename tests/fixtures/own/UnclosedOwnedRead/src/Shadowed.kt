package reads.shadow

import java.io.File
import java.io.InputStream
import java.io.Reader

fun InputStream.readBytes(): ByteArray = use { byteArrayOf() }
fun Reader.readText(): String = use { "closed" }
fun bytes(file: File) = file.inputStream().readBytes()
fun text(file: File) = file.bufferedReader().readText()
