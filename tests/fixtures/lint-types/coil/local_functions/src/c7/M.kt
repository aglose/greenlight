package c7
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
class R { fun b(v: ImageView, b: ImageRequest.Builder) { class In(val x: ImageRequest.Builder.() -> Unit) { fun g(x: ImageRequest.Builder.() -> Unit) {} }
 In({ error("local class ctor") }).g { error("local class member") } } }

