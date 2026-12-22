package common

import java.lang.reflect.AccessibleObject
import java.lang.reflect.Method

class Foo {
    @JvmField var f: Any? = null

    fun m() = Unit

    fun n() = Unit
}

class Holder(val m: Method)

// Extensions of another file.
fun <T : AccessibleObject> T.opened(): T {
    isAccessible = true
    return this
}

fun Method.logged(): Method = this
