package fixtures.unclosedfilesstream

import java.nio.file.Files
import java.nio.file.Path

@Suppress("UnclosedFilesStream")
fun suppressed(dir: Path): Long = Files.list(dir).count()
