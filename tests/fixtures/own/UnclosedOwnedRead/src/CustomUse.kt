package reads.customuse

import java.io.File
import java.io.InputStream

fun <R> InputStream.use(action: (InputStream) -> R) = action(this)
fun shadowedUse(file: File) = file.inputStream().readBytes()
fun beforeWrapper(file: File) = file.inputStream().reader().readText()
