// Issue 174: an expression body takes the `;` after it (`parseFunctionBody`), so in a block
// a statement after it on the same line is an error, as kotlinc 2.2.0 reports; not in a class
// body, at top level or in a script, whose declarations need no separator.
fun a(v: Int) { fun inner() = v; inner() }
fun g(v: Int) { fun inner() = v; val y = 2 }
fun h() { val l = { fun inner() = 1; inner() } }
fun i() { fun x() = 1; fun y() = 2 }
fun f(v: Int) { fun inner() = v; }
fun j() { fun x() = 1;; ;x() }
fun k() { fun x() = 1
  ; x() }
fun l(b: Boolean) { if (b) { fun x() = 1; x() } }
fun m(b: Int) { when (b) { 1 -> { fun x() = 1; x() } } }
val p: Int get() { fun x() = 1; return x() }
class C {
  init { fun x() = 1; x() }
  fun inner() = 1; fun other() = 2
  val q get() = 1; val r = 2
  fun s() = 1;
}
object O { fun inner() = 1; val z = 2 }
interface I { fun inner() = 1; fun other() }
abstract class A { abstract fun x(); fun y() = 1; val z = 2 }
fun top() = 1; fun top2() = 2
fun anon() { val f = fun() = 1; f() }
fun t() = 1;
