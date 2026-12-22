package test.priv
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
import lib.Priv
val image: String = ""
val image2: ImageView get() = TODO()
val comp: String = ""
val str: ImageView get() = TODO()
fun String.load(a: Any?, b: () -> Unit) {}
fun make(b: () -> Unit) {}
fun make2(b: ImageRequest.Builder.() -> Unit) {}
fun lam(b: () -> Unit) {}
fun cmake(b: () -> Unit) {}
fun prot(b: () -> Unit) {}
class D : Priv() {
    fun f() {
        image.load(1) { error("private in the superclass") }
        image2.load(1) { error("private object in the superclass") }
        comp.load(1) { error("private companion of the superclass") }
        str.load(1) { error("private string in the superclass") }
        make { error("private function in the superclass") }
        make2 { error("private function in the superclass 2") }
        cmake { error("private companion function") }
        prot { error("protected") }
    }
}
fun Priv.ext() {
    image.load(1) { error("ext: private") }
    str.load(1) { error("ext: private str") }
    make { error("ext: private function") }
    make2 { error("ext: private function 2") }
    prot { error("ext: protected") }
}
fun use(p: Priv) { p.apply { image.load(1) { error("apply: private") }; make { error("apply: private") }; prot { error("apply: protected") } }; with(p) { str.load(1) { error("with: private") } } }
fun Priv.make(b: () -> Unit) {}
fun use2(p: Priv) { p.make { error("extension, the member is private") } }
class Oth { private val iv: ImageView get() = TODO(); private fun mk(): ImageRequest.Builder = TODO(); private fun go(b: ImageRequest.Builder.() -> Unit) {} }
val Oth.iv: String get() = ""
fun Oth.go(b: () -> Unit) {}
fun Oth.mk(): String = ""
fun use3(o: Oth) { o.iv.load(1) { error("private iv, extension String") }; o.go { error("private go, extension") }; o.mk().apply { error("private mk, extension") } }
