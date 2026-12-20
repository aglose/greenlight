package fixtures.unclosedfilesstream

import java.nio.file.Files
import java.nio.file.Path

fun safeCount(dir: Path): Long = Files.list(dir).use { it.count() }

fun safeLines(file: Path): String = Files.lines(file).use { s -> s.filter { it.isNotEmpty() }.findFirst().orElse("") }

// User-defined Stream extension that closes the stream itself.
fun java.util.stream.Stream<Path>.count(tag: String): Long = use { it.count() }
fun customClosingExt(dir: Path): Long = Files.list(dir).count("ok")
