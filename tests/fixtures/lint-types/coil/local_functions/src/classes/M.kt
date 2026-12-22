package b2
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
class R1(val s: String) { fun b() { fun g(x: ImageRequest.Builder.() -> Unit) {}
 g { error("1") }
 s.run { fun k(x: ImageRequest.Builder.() -> Unit) {}
 k { error("2") } } } }
