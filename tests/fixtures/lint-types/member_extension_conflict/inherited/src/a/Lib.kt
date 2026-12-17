package a
interface I { fun m() }
interface GI<T> { fun put(t: T) }
abstract class X : GI<String>
abstract class A : I
abstract class C : A(), I
abstract class D : A()
open class AO : I { override fun m() {} }
class CO : AO(), I
interface Q : I
abstract class E : Q, I
class Outer { class Nested { fun nm(x: Int) {} } }
open class Ov { open fun ov(s: String) {}; open fun ov(i: Int) {} }
class Ov2 : Ov() { override fun ov(s: String) {} }
