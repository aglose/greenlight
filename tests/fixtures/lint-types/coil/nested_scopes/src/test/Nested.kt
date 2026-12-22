package test.nested
import android.content.Context
import android.view.View
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest

val image: String = ""
val picture: ImageView get() = TODO()
fun String.load(a: Any?, b: () -> Unit) {}
fun make(): String = ""
fun String.go(b: () -> Unit) {}
fun ImageRequest.Builder.go(b: () -> Unit) {}
fun load(a: Any?, b: () -> Unit) {}
fun View.show(b: () -> Unit) {}

class Outer(val image: ImageView, val picture: String) {
    fun make(): ImageRequest.Builder = TODO()
    val builder: ImageRequest.Builder = TODO()
    class Nested {
        fun a() { image.load(1) { error("nested: outer image is no ImageView here") } }
        fun b() { picture.load(1) { error("nested: top-level picture is one") } }
        fun c() { make().go { error("nested: top-level make()") } }
    }
    inner class Inner {
        fun a() { image.load(1) { error("inner: outer image") } }
        fun b() { picture.load(1) { error("inner: outer picture") } }
        fun c() { make().go { error("inner: outer make()") } }
    }
    object Obj {
        fun a() { image.load(1) { error("obj") } }
        fun b() { picture.load(1) { error("obj") } }
        fun c() { make().go { error("obj") } }
    }
    companion object {
        fun a() { image.load(1) { error("comp") } }
        fun b() { picture.load(1) { error("comp") } }
        fun c() { make().go { error("comp") } }
        val p = image.load(1) { error("comp init") }
    }
    interface I { fun a() { image.load(1) { error("iface") } }; fun c() { make().go { error("iface") } } }
    enum class E { A { override fun a() { image.load(1) { error("entry") } } }; open fun a() { image.load(1) { error("enum") } } }
    val anon = object : Runnable { override fun run() { image.load(1) { error("anon") }; make().go { error("anon") } } }
}

class MyImage(c: Context) : ImageView(c) {
    fun x() { load(1) { error("implicit this") } }
    class Nested { fun a() { load(1) { error("nested in a view: top-level load") } } }
    inner class Inner { fun a() { load(1) { error("inner in a view") } } }
    companion object { fun a() { load(1) { error("companion in a view") } } }
}

open class Base { companion object { val image: ImageView get() = TODO(); fun make(): ImageRequest.Builder = TODO() } }
class Derived : Base() {
    fun a() { image.load(1) { error("super's companion") } }
    class N { fun a() { image.load(1) { error("nested, super's companion") }; make().go { error("nested, super's companion") } } }
    object O { fun a() { image.load(1) { error("obj, super's companion") } } }
}

open class HasError { fun error(message: String) {} }
class Out2 : HasError() {
    fun a(v: ImageView) { v.load(1) { error("member") } }
    class N { fun a(v: ImageView) { v.load(1) { error("nested: not a member") } } }
}
class Out3 { companion object { fun error(message: String) {} }
    class N { fun a(v: ImageView) { v.load(1) { error("companion's") } } } }
