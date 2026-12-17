package a
interface I { fun m() }
interface J { fun m() }
abstract class Both : I, J { }
open class Impl : I { override fun m() {} }
class Impl2 : Impl()
interface GI<T> { fun put(t: T) }
class GImpl : GI<String> { override fun put(t: String) {} }
class GImpl2 : GI<String> by GImpl()
interface K : I
class KK(val i: I) : K, I by i
