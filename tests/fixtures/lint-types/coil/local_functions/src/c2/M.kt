package c2
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
class R { fun b(v: ImageView, b: ImageRequest.Builder) { fun ImageRequest.Builder.go(y: () -> Unit) {}
 b.go { error("local ext") }
 b.apply { go { error("local ext in lib apply") } }
 with("") { b.go { error("local ext 2") } } } }

