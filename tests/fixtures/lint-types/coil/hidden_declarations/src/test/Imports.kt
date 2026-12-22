package test.imports
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
import lib.Obj.image
import lib.Obj.str
import lib.Obj.make
import lib.*
val pic: String = ""
fun String.load(a: Any?, b: () -> Unit) {}
fun f() {
    image.load(1) { error("imported member beats package's star") }
    str.load(1) { error("string") }
    make().apply { error("imported object function") }
    pic.load(1) { error("own package's String") }
    lib.pic.load(1) { error("qualified") }
    lib.image.load(1) { error("qualified string") }
    Obj.Deep.image.load(1) { error("deep") }
    Obj.image.load(1) { error("Obj") }
    both.load(1) { error("property and object") }
}
fun hid(b: () -> Unit) {}
fun g() { hid { error("private in the other file") }; vis { error("visible") } }
