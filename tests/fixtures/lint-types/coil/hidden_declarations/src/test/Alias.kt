package test.alias
import android.widget.ImageView
import coil3.load
import lib.image as pic
import lib.pic as image
import lib.Obj as O
import coil3.request.ImageRequest as Req
import coil3.request.ImageRequest.Builder
import coil3.request.ImageRequest.Builder as RB
fun String.load(a: Any?, b: () -> Unit) {}
fun f(c: android.content.Context) {
    pic.load(1) { error("alias of a string") }
    image.load(1) { error("alias of a view") }
    O.image.load(1) { error("alias of an object") }
    Req.Builder(c).apply { error("alias of the request") }
    Builder(c).run { error("Builder") }
    RB(c).run { error("RB") }
    Req.Builder::class.java.apply { error("class") }
}
