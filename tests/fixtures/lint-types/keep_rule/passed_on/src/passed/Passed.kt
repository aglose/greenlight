package passed

import common.Foo
import common.Holder
import common.logged
import common.opened
import java.lang.reflect.AccessibleObject
import java.lang.reflect.Constructor
import java.lang.reflect.Member
import java.lang.reflect.Method

fun <T : AccessibleObject> T.open(): T = apply { isAccessible = true }

fun <T> T.same(): T = this

fun <T : Any> T.sameOrNull(): T? = this

inline fun <T> T.tapped(block: (T) -> Unit): T {
    block(this)
    return this
}

inline fun <reified T : AccessibleObject> AccessibleObject.of(): T = this as T

inline fun <reified T> Constructor<T>.logged(): Constructor<T> = this

fun Method.log(): Method = this

fun Method?.orThrow(): Method = this!!

fun Member.asMethod(): Method = this as Method

fun <T> Array<T>.sameArray(): Array<T> = this

@Deprecated("", level = DeprecationLevel.HIDDEN)
fun Method.hidden(): Method = this

// Lint loses a value where a function on a type parameter or an array returns it.
class Lost {
    fun open(o: Foo) = Foo::class.java.getMethod("m").open().invoke(o)

    fun openField(o: Foo) = Foo::class.java.getField("f").open().get(o)

    fun openVariable(o: Foo) {
        val m = Foo::class.java.getMethod("m").open()
        m.invoke(o)
    }

    fun openConstructor() = Foo::class.java.getConstructor().open().newInstance()

    fun opened(o: Foo) = Foo::class.java.getMethod("m").opened().invoke(o)

    fun same(o: Foo) = Foo::class.java.getMethod("m").same().invoke(o)

    fun sameOrNull(o: Foo) = Foo::class.java.getMethod("m").sameOrNull()?.invoke(o)

    fun tapped(o: Foo) = Foo::class.java.getMethod("m").tapped { it.isAccessible = true }.invoke(o)

    fun first(o: Foo) = Foo::class.java.declaredMethods.first { it.name == "m" }.open().invoke(o)

    fun sameArray(o: Foo) = Foo::class.java.declaredMethods.sameArray().first { it.name == "m" }.invoke(o)

    fun reversed(o: Foo) = Foo::class.java.declaredMethods.reversedArray().first { it.name == "m" }.invoke(o)

    fun onEach(o: Foo) = Foo::class.java.declaredMethods.onEach { it.isAccessible = true }.first { it.name == "m" }.invoke(o)

    fun hidden(o: Foo) = Foo::class.java.getMethod("m").hidden().invoke(o)

    fun reified(o: Foo) = Foo::class.java.getMethod("m").of<Method>().invoke(o)

    fun reifiedConstructor() = Foo::class.java.getConstructor().logged().newInstance()
}

class Followed {
    fun log(o: Foo) = Foo::class.java.getMethod("m").log().invoke(o)

    fun logged(o: Foo) = Foo::class.java.getMethod("m").logged().invoke(o)

    fun orThrow(o: Foo) = Foo::class.java.getMethod("m").orThrow().invoke(o)

    fun asMethod(o: Foo) = Foo::class.java.getMethod("m").asMethod().invoke(o)

    fun apply(o: Foo) = Foo::class.java.getMethod("m").apply { open() }.invoke(o)

    fun also(o: Foo) = Foo::class.java.getMethod("m").also { it.open() }.invoke(o)

    fun takeIf(o: Foo) = Foo::class.java.getMethod("m").takeIf { it.isBridge }?.invoke(o)

    fun statement(o: Foo) {
        val m = Foo::class.java.getMethod("m")
        m.open()
        m.invoke(o)
    }
}

// A variable has the name of another object's property.
class Named {
    private val m = Foo::class.java.getMethod("m")

    fun ofThis(o: Foo) {
        val m = Foo::class.java.getMethod("n")
        this.m.invoke(o)
    }

    fun ofHolder(o: Foo, h: Holder) {
        val m = Foo::class.java.getMethod("n")
        h.m.invoke(o)
    }

    fun both(o: Foo, h: Holder?) {
        val m = Foo::class.java.getMethod("n")
        h?.m?.invoke(o)
        m.invoke(o)
    }
}

class Parameter(var m: Method) {
    init {
        this.m = Foo::class.java.getMethod("m")
        this.m.invoke(null)
    }
}
