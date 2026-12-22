package e2
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
expect fun go(x: ImageRequest.Builder.() -> Unit)
fun other() {}
expect fun ImageRequest.Builder.ext(x: () -> Unit)
expect class X(x: ImageRequest.Builder.() -> Unit)
