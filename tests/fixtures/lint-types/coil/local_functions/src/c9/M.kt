package c9
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
fun q() {}
class R { fun b(v: ImageView, b: ImageRequest.Builder) { fun ImageRequest.Builder.go(y: () -> Unit) { go { error("implicit") } }
 b.go { error("x") }
 fun ImageView.load(x: Int, y: () -> Unit) { load(1) { error("implicit load") } } } }

