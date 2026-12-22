package e1
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
expect class X { fun go(x: ImageRequest.Builder.() -> Unit); class N { fun go(x: ImageRequest.Builder.() -> Unit) }; companion object { fun co(x: ImageRequest.Builder.() -> Unit) } }
expect object Y { fun go(x: ImageRequest.Builder.() -> Unit) }

