package test.positions

import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest

annotation class Marker(val value: String)

interface Named {
    val name: String
}

open class Super(val name: String) {
    constructor(number: Int, name: String) : this(name)
}

operator fun String.get(name: String): String = name
infix fun String.combine(other: String): String = other
operator fun String.rangeTo(other: String): List<String> = listOf(other)

class Positions(private val view: ImageView, private val names: MutableList<String>) {
    val top = view.load(1) { error("property") }
    val computed get() = view.load(1) { error("getter") }
    val delegated by lazy { view.load(1) { error("delegate") } }

    init {
        view.load(1) { error("init") }
    }

    constructor(view: ImageView) : this(view, mutableListOf()) {
        view.load(1) { error("secondary constructor") }
    }

    fun positions(condition: Boolean, value: String?, builder: ImageRequest.Builder) {
        view.load(1) {
            val lazily by lazy<String> { error("lazy") }
            val (a, b) = Pair(1, error("destructuring") as String)
            val (c, d) = error("destructured") as Pair<Int, Int>
            var x: String = value ?: error("elvis")
            x += error("plus assign")
            x = error("assignment")
            names[0] = error("index assignment")
            names[error("index")]
            "a"[error("operator get")]
            "a" combine error("infix")
            "a" + error("plus")
            for (i in "a"..error("range")) error("for")
            for (i in error("for range") as List<Int>) Unit
            while (error("while") as Boolean) error("body")
            do { error("do") } while (error("do while") as Boolean)
            when (error("subject") as Int) {
                error("condition") as Int -> error("branch")
                in error("range") as IntRange -> { error("block") }
                else -> Unit
            }
            when {
                error("when condition") as Boolean -> Unit
                condition -> error("when branch")
            }
            if (error("if") as Boolean) Unit else error("else")
            throw error("throw")
        }
        view.load(1) {
            val r = if (condition) "a" else error("if expression")
            val s = when { condition -> "a"; else -> error("when expression") }
            val t = try { "a" } catch (e: Exception) { error("catch expression") }
            val u = (error("parenthesized"))
            val v = (error("cast") as String).length
            val w = error("qualified").hashCode()
            val y = value?.length ?: error("safe elvis")
            val z = !(error("not") as Boolean)
            val m = listOf(error("argument"))
            val n = arrayOf(1, error("argument"))
            val o = "$value ${error("template")}"
            val p = """${error("raw template")}"""
            val q = error("class")::class
            val aa = label@ error("labeled")
            val ab = @Suppress("Unused") error("annotated")
            val ac = error(error("argument of itself"))
            val ad = object : Super(error("super argument")) {
                val field: String = error("field")
                val getter: String get() = error("getter")
                val lazily by lazy { error("lazy") }

                init {
                    error("init")
                }

                override fun toString(): String = error("body")
            }
            val ae = object : Named by (error("delegate") as Named) {}
            fun defaults(text: String = error("default")): String = text
            val af = { text: String -> error("lambda body") }
            val ag = fun(text: String): String { error("anonymous function") }
            val ah = fun(text: String): String = error("anonymous function")
            class Local(val text: String = error("constructor default")) : Super(error("super argument")) {
                constructor(number: Int) : this(error("this argument") as String)

                companion object {
                    val field = 1
                }
            }
            run { return@run error("return label") }
            value?.let { error("let") }
            value?.also { return@load }?.let { error("chain") }
            builder.apply { error("nested builder") }
            error("a"); error("b")
            if (condition) error("if") else if (value == null) error("else if")
            size(1).let { error("let in lambda") }.apply { error("after") }
        }
    }

    suspend fun suspending() {
        view.load(1) { error("suspend") }
    }

    companion object {
        fun ImageView.companion() = load(1) { error("companion") }
    }
}

object Single {
    fun ImageView.single() = load(1) { error("object") }
}

enum class Entry {
    ONE {
        override fun f(view: ImageView) {
            view.load(1) { error("enum entry") }
        }
    };

    abstract fun f(view: ImageView)
}

interface WithDefault {
    fun f(view: ImageView) {
        view.load(1) { error("interface") }
    }
}

fun ImageView.expression() = load(1) { error("top level") }
val ImageView.property get() = load(1) { error("extension property") }
val builderProperty = listOf<ImageRequest.Builder>().map { error("top-level property") }
@Marker("a") fun annotated(view: ImageView) = view.load(1) { error("annotated function") }
