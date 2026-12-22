package c1
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
class R { fun b(v: ImageView, b: ImageRequest.Builder) { fun ImageView.load(x: Int, y: () -> Unit) {}
 v.load(1) { error("local load") } } }

