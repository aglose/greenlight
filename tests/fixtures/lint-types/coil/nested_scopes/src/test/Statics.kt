package test.statics
import android.content.Context
import android.view.View
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest

val image: ImageView get() = TODO()
val pic: String = ""
fun String.load(a: Any?, b: () -> Unit) {}
fun make(): ImageRequest.Builder = TODO()
fun String.go(b: () -> Unit) {}
fun ImageRequest.Builder.go(b: () -> Unit) {}

open class Base { companion object { val image: String = ""; val pic: ImageView get() = TODO(); fun make(): String = "" } 
  open class nestedCls; object nestedObj { val image = "" } ; object made { operator fun invoke(): String = "" } }
class Derived : Base() {
    val a = image.load(1) { error("super's companion image is a String") }
    fun b() { image.load(1) { error("super's companion image is a String") }; make().go { error("super's companion make") } }
    fun c() { pic.load(1) { error("super's companion pic") } }
    class N { fun b() { image.load(1) { error("nested") }; make().go { error("nested") } } }
    companion object { fun b() { image.load(1) { error("comp") }; make().go { error("comp") } } }
}
interface Itf { companion object { val image: String = ""; fun make(): String = "" } }
class Impl : Itf { fun b() { image.load(1) { error("an interface's companion is not in scope") }; make().go { error("not in scope") } } }
class Ext(val s: String) {
    fun x() = object : Base() { fun y() { image.load(1) { error("object literal of Base") }; make().go { error("object literal of Base") } } }
    fun z() { class L : Base() { fun y() { image.load(1) { error("local class of Base") }; pic.load(1) { error("local class of Base") } } } }
}
enum class Kind(val image: String) { A("") { override fun f() { image.load(1) { error("entry, inherited image") } } }, B(""); 
    open fun f() { image.load(1) { error("enum image") } }
    companion object { fun g() { image.load(1) { error("enum companion: top-level image") } } } }
object Holder { val image = ""; class N { fun f() { image.load(1) { error("nested in an object: the object's") } } } 
   object M { fun f() { image.load(1) { error("object in object: the object's") } }  } }
class HasComp { companion object { val image = ""; class Deep { fun f() { image.load(1) { error("in companion's class") } } } }
   class N { fun f() { image.load(1) { error("nested: the companion's") } } } }
class Two(val image: String) { class N { inner class I { fun f() { image.load(1) { error("inner of nested") } } }; fun lam() = { image.load(1) { error("lambda in nested") } } } }
class Three { val image = ""; interface Cb { fun go() = image.load(1) { error("nested interface") } }
   val r = object : Cb { override fun go() = image.load(1) { error("anonymous in Three") } } }
class Par(val image: String) { class N(x: Unit = image.load(1) { error("nested ctor default") }, val y: Unit = Unit) : Base2(run { image.load(1) { error("nested super arg") } }) }
open class Base2(x: Unit)
class Sec { val image = ""; constructor(x: Int = 1, y: Unit = image.load(1) { error("secondary default") }) }
class Err1 { fun error(message: Any) {} ; class N { fun f() { image.load(1) { error("not Err1's") } } }; object O { fun f() { image.load(1) { error("not Err1's") } } } }
open class Err2 { companion object { fun error(message: Any) {} } }
class Err3 : Err2() { fun f() { image.load(1) { error("Err2's companion's") } }; class N { fun f() { image.load(1) { error("Err2's companion's, nested") } } } }
class ErrView(c: Context) : ImageView(c) { fun error(message: Any) {}
   fun f() { load(1) { error("member") } }
   class N(c: Context) : ImageView(c) { fun f() { load(1) { error("nested view: kotlin.error") } } } }
class ExtErr { fun ImageRequest.Builder.error(message: String) {}; fun ImageView.load(a: Any?, b: () -> Unit) {}
   class N { fun f(b: ImageRequest.Builder) { b.apply { error("nested: no member extension") } } }
   fun f(b: ImageRequest.Builder) { b.apply { error("member extension") } } }
class Jv : View.OnClickListener { override fun onClick(v: View) { }; class Q : View(null as Context) { fun f() { image.load(VISIBLE) { error("java static in super") }; fun g() { if (GONE == 1) image.load(1) { error("java") } } } } }
