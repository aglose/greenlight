package c5
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
class R { fun b(v: ImageView, b: ImageRequest.Builder) { val g: (ImageRequest.Builder.() -> Unit) -> Unit = {}
 g { error("local val") } } }

