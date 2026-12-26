package reads

import java.io.File

@Suppress("UnclosedOwnedRead")
fun suppressed(file: File) = file.inputStream().readBytes()
