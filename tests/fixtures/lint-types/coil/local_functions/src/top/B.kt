package b
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
fun top() { fun g(x: (ImageRequest.Builder) -> Unit) {}
     g { error("b top") }
     fun h(x: () -> ImageRequest.Builder) {}
     h { error("b h") }
     fun i(x: () -> Unit): ImageRequest.Builder = TODO()
     i { error("b i") }
     fun j(y: List<ImageRequest.Builder>?, x: () -> Unit) {}
     j(null) { error("b j") }
     fun k(y: ((ImageRequest.Builder) -> Unit)?, x: () -> Unit) {}
     k(null) { error("b k") }
     fun l(x: suspend (ImageRequest.Builder) -> Unit) {}
     l { error("b l") }
}
