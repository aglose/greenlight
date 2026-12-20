package fixtures.unclosedfilesstream

import java.nio.file.Files
import java.nio.file.Path

fun fileCount(dir: Path): Long = Files.list(dir).count()

fun firstLine(file: Path): String = Files.lines(file).filter { it.isNotEmpty() }.findFirst().orElse("")

fun walkCount(dir: Path): Long = Files.walk(dir).count()
