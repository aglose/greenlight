package lib
import android.widget.ImageView
import coil3.request.ImageRequest.Builder
@JvmInline value class Size(val v: Int)
@JvmInline value class Url(val v: String) { fun load(f: () -> Unit) = Unit }
fun ImageView.load(f: () -> Unit) = Unit
fun ImageView.show(f: () -> Unit) = Unit
fun ImageView.sized(s: Size, f: () -> Unit) = Unit
fun plain(f: () -> Unit) = Unit
fun conf(f: Builder.() -> Unit) = Unit
