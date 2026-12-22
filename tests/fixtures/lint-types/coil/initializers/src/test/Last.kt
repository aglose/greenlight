package p
import android.widget.ImageView
import coil3.load
fun go(a: () -> Unit) {}
fun <T> gt(a: () -> T) {}
fun w1(v: ImageView, k: Int) { when (k) { 1 -> { class A { fun u() { v.load(1) { error("when last") } } } }
  2 -> { class B { fun u() { v.load(1) { error("when not last") } } }; go { } }
  3 -> { fun x() { v.load(1) { error("when last fun") } } }
  4 -> { val o = object { fun u() { v.load(1) { error("when last object") } } } }
  5 -> { val o by lazy { v.load(1) { error("when last delegate") } } }
  6 -> { object { fun u() { v.load(1) { error("when last anonymous object") } } } }
  7 -> { val (a, b) = Pair(1, v.load(1) { error("when last destructuring") }) }
  8 -> { var y: Any = 1; y = v.load(1) { error("when last assignment") } }
  else -> { v.load(1) { error("when last call") } } } }
fun w2(v: ImageView, k: Boolean) { if (k) { class A { fun u() { v.load(1) { error("if last") } } } } else { class B { fun u() { v.load(1) { error("else last") } } } } }
fun w3(v: ImageView, k: Boolean) { val x = if (k) { class A { fun u() { v.load(1) { error("if value last") } } } } else { fun q() { v.load(1) { error("else value last fun") } } } }
fun w4(v: ImageView) { try { class A { fun u() { v.load(1) { error("try last") } } } } catch (e: Exception) { class A { fun u() { v.load(1) { error("catch last") } } } } finally { class A { fun u() { v.load(1) { error("finally last") } } } } }
fun w5(v: ImageView) { go { class A { fun u() { v.load(1) { error("lambda last") } } } }; gt { class A { fun u() { v.load(1) { error("lambda T last") } } } }; run { class A { fun u() { v.load(1) { error("run last") } } } } }
fun w6(v: ImageView) { for (i in 1..2) { class A { fun u() { v.load(1) { error("for last") } } } }; while (true) { class A { fun u() { v.load(1) { error("while last") } } } } }
fun w7(v: ImageView) = when { true -> { class A { fun u() { v.load(1) { error("when value last") } } } }
  else -> { typealias Q = Int; class A { fun u() { v.load(1) { error("when value last 2") } } }; } }
fun w8(v: ImageView, k: Any) { when (val z = k) { is Int -> { class A { fun u() { v.load(1) { error("subject var last") } } } }
  is String -> { fun u() { v.load(1) { error("subject var last fun") } } }
  else -> { @Suppress("x") class A { fun u() { v.load(1) { error("annotated last") } } } } } }
fun w9(v: ImageView, k: Any) { when (k) { is Int -> { when (k) { 1 -> { class A { fun u() { v.load(1) { error("nested") } } } } } }
  is String -> { if (k == "") { class A { fun u() { v.load(1) { error("if in when") } } } } }
  is Long -> { enumOf(); interface A { fun u(v: ImageView) { v.load(1) { error("interface last") } } } }
  is Byte -> { object A { fun u(v: ImageView) { v.load(1) { error("named object last") } } } }
  else -> { run { class A { fun u() { v.load(1) { error("run in when") } } } } } } }
fun enumOf() {}
