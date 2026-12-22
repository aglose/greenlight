package others

import coil3.request.ImageRequest

object Reporter {
    fun error(message: String) = Unit
}

enum class Level {
    error, warning;

    operator fun invoke(message: String) = Unit
}

enum class Quiet { error }

class Tool {
    fun error(message: String) = Unit
    fun fine() = Unit
}

fun log(message: String) = Unit
fun ImageRequest.Builder.failing(message: String) = Unit
fun <T> T.configure(block: T.() -> Unit): T = this
fun <T, R> T.convert(block: (T) -> R): R = block(this)
fun <T> build(first: T, block: T.() -> Unit) = Unit
fun tool(block: Tool.() -> Unit) = Unit
fun tool(name: String, block: (Tool) -> Unit) = Unit
