package split

fun prefix(value: String) = value.split(':').first()
fun suffix(path: String) = path.split("/").last()
fun lastLine(text: String) = text.split('\n').last()
fun firstLine(text: String) = text.split("|").first()
fun symbol(value: String) = value.split('π').last()
