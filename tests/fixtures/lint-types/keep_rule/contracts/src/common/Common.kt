package common

import kotlin.contracts.ExperimentalContracts
import kotlin.contracts.contract

open class Base
class Foo : Base()
class Bar : Base()
class Gen<T>(val k: Class<T>, var v: T) {
    fun g(): Class<T> = k
}

@OptIn(ExperimentalContracts::class)
fun Any?.isFoo(): Boolean {
    contract { returns(true) implies (this@isFoo is Foo) }
    return this is Foo
}

@OptIn(ExperimentalContracts::class)
infix fun Any?.isA(k: Any): Boolean {
    contract { returns(true) implies (this@isA is Foo) }
    return this is Foo
}

@OptIn(ExperimentalContracts::class)
operator fun Base.not(): Boolean {
    contract { returns(true) implies (this@not is Foo) }
    return this is Foo
}

@OptIn(ExperimentalContracts::class)
fun assertFoo(o: Any?) {
    contract { returns() implies (o is Foo) }
    require(o is Foo)
}

fun log(o: Any?) = println(o)

class Checks {
    @OptIn(ExperimentalContracts::class)
    fun ok(o: Any): Boolean {
        contract { returns(true) implies (o is Foo) }
        return o is Foo
    }
}
