package test.local
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
open class Up { open fun f(x: () -> Unit) {}; open fun g(x: ImageRequest.Builder.() -> Unit) {}; fun h(x: Int) {}; fun error(m: String) {} }
fun u(v: ImageView) {
    class L : Up() { fun f(x: ImageRequest.Builder.() -> Unit) {}; override fun g(x: ImageRequest.Builder.() -> Unit) {}; fun h(x: ImageRequest.Builder.() -> Unit) {}
        fun u() { f { error(1) }; g { error(2) }; h { error(3) } } }
    val o = object : Up() { fun f(x: ImageRequest.Builder.() -> Unit) {}; override fun g(x: ImageRequest.Builder.() -> Unit) {}; fun error(m: Int) {}
        fun u() { f { error(1) }; g { error("a") }; g { error(1) }; g { error(1f) }; v.load(1) { error("inherited") } } }
}
