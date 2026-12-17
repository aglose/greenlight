package test.pkg

import com.google.errorprone.annotations.Immutable
import com.google.errorprone.annotations.Immutable as Imm2

@Immutable interface ImmI
@Immutable interface ImmJ
interface Plain
@Immutable open class ImmOpen { val z = 1 }
@Immutable abstract class ImmAbs(var p: Int)
open class Mid : ImmOpen()
@Immutable open class ImmGen<T>

class Impl : ImmI { var x = 1 }
class Impl2 : Plain, ImmI
class Impl3 : ImmI, ImmJ
class Impl4 : ImmOpen(), ImmJ { var y = 1 }
interface SubI : ImmI
object Obj : ImmI { var o = 1 }
/** doc */
class Impl5 : ImmI
// comment
@Deprecated("x")
class Impl6 : ImmI
enum class En : ImmI { A }
class Sub : ImmOpen() { var q = 1; val l: List<Int> = listOf() }
class Sub2 : Mid() { var q = 1 }
class Sub3(var a: Int) : ImmAbs(1)
class Sub4 : ImmGen<String>() { var q = 1 }
class Sub5 : ImmOpen(), Plain { var q = 1 }
class Outer { class N : ImmI; inner class I : ImmOpen() { var r = 1 } }
class Comp { companion object : ImmI { var c = 1 } }
val anon = object : ImmI { var a = 1 }
fun f() { class L : ImmI }
data class D(val a: Int) : ImmI
abstract class AbsImpl : ImmI
sealed class Se : ImmI
@Imm2 class Aliased(var a: Int)
@com.google.errorprone.annotations.Immutable class Qualified(var a: Int)
@Immutable class WithSuper(var a: Int) : Exception()
@Immutable class WithOpen(var a: Int) : OpenWithVar()
open class OpenWithVar { var w = 1 }
@Immutable class WithIface(var a: Int) : Plain, java.io.Serializable
@Immutable class Gen2(var a: Int) : ImmGen<List<Int>>()
class Fun : () -> Unit, ImmI { override fun invoke() {} }
interface SubSubI : SubI
class ViaSubI : SubI
class Ex : Exception(), ImmI
typealias II = ImmI
class ViaAlias : II
class Del(i: ImmI) : ImmI by i
class Mixed : ImmOpen(), ImmI { var m = 1 }
@Deprecated("x") class AnnotatedOther : ImmI
class Holder { companion object Named : ImmI }
class Generic<T> : ImmGen<T>() { val t: T? = null }
