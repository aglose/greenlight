package a
open class GBase<T> { fun plain(x: Int) {}; fun gen(t: T) {}; fun ret(): T? = null }
class GY : GBase<String>()
open class GMid<T> : GBase<T>()
class GZ : GMid<String>()
open class GMid2 : GBase<String>()
class GW : GMid2()
interface GIface<T> { fun take(t: T) }
abstract class GImplA : GIface<String>
abstract class GImplB : GImplA(), GIface<String>
