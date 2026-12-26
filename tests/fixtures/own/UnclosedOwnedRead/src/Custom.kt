package reads.custom

import java.io.File
import java.io.InputStream

fun File.inputStream(): InputStream = "in memory".byteInputStream()
fun File.reader() = "in memory".reader()
fun bytes(file: File) = file.inputStream().readBytes()
fun text(file: File) = file.reader().readText()
