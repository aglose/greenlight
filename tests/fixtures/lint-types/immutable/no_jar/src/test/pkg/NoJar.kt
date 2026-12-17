package test.pkg

import com.google.errorprone.annotations.Immutable

@Immutable class NoJar(var a: Int, val l: List<Int>)
@Immutable interface I
class Impl : I
@com.google.errorprone.annotations.Immutable class NoJar2(var a: Int)
@Immutable open class Base
class Sub : Base() { var x = 1 }
