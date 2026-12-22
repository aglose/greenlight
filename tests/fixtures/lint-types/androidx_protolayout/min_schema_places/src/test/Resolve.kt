package test

import androidx.wear.protolayout.expression.RequiresSchemaVersion
import androidx.wear.protolayout.expression.RequiresSchemaVersion as Needs

typealias Schema = RequiresSchemaVersion

@JvmInline
value class Id(val n: Int)

@Needs(major = 1, minor = 200)
fun imported() = 1

@Schema(major = 1, minor = 200)
fun aliased() = 1

@RequiresSchemaVersion(major = 1, minor = 200)
inline fun <reified T> reified(t: T) = t is String

@RequiresSchemaVersion(major = 1, minor = 200)
suspend fun suspending() = 1

@RequiresSchemaVersion(major = 1, minor = 200)
fun mangled(id: Id) = id.n

@RequiresSchemaVersion(major = 1, minor = 200)
@JvmName("other")
fun renamed() = 1

@RequiresSchemaVersion(major = 1, minor = 200)
@JvmSynthetic
fun synthetic() = 1

@RequiresSchemaVersion(major = 1, minor = 200)
internal fun internals() = 1

@RequiresSchemaVersion(major = 1, minor = 200)
private fun privates() = 1

@RequiresSchemaVersion(major = 1, minor = 200)
fun Int.extension() = 1

@RequiresSchemaVersion(major = 1, minor = 200)
fun <T> generics(t: T) = t

@RequiresSchemaVersion(major = 1, minor = 200)
fun vararg(vararg n: Int) = n.size

@RequiresSchemaVersion(major = 1, minor = 200)
@Deprecated("hidden", level = DeprecationLevel.WARNING)
fun deprecated() = 1

@RequiresSchemaVersion(major = 1, minor = 200)
tailrec fun recursive(n: Int): Int = if (n == 0) 0 else recursive(n - 1)

fun unannotated(n: Int) = n

@RequiresSchemaVersion(major = 1, minor = 200)
fun unannotated(s: String) = s

object Singleton {
    @RequiresSchemaVersion(major = 1, minor = 200)
    fun member() = 1

    @JvmStatic
    @RequiresSchemaVersion(major = 1, minor = 200)
    fun static() = 1
}

class Host {
    @RequiresSchemaVersion(major = 1, minor = 200)
    internal fun internals() = 1

    @RequiresSchemaVersion(major = 1, minor = 200)
    private fun privates() = 1

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun mangled(id: Id) = id.n

    @RequiresSchemaVersion(major = 1, minor = 200)
    operator fun invoke() = 1

    companion object {
        @RequiresSchemaVersion(major = 1, minor = 200)
        fun member() = 1

        @JvmStatic
        @RequiresSchemaVersion(major = 1, minor = 200)
        fun static() = 1

        @RequiresSchemaVersion(major = 1, minor = 200)
        operator fun invoke(n: Int) = Host()
    }

    fun use() {
        internals()
        privates()
        this.internals()
        member()
        static()
        this()
    }
}

fun interface Sam {
    @RequiresSchemaVersion(major = 1, minor = 200)
    fun call(): Int
}

@JvmInline
value class Boxed @RequiresSchemaVersion(major = 1, minor = 200) constructor(val n: Int) {
    @RequiresSchemaVersion(major = 1, minor = 200)
    fun member() = n
}

data class Data @RequiresSchemaVersion(major = 1, minor = 200) constructor(val n: Int = 1)

class Optional @JvmOverloads @RequiresSchemaVersion(major = 1, minor = 200) constructor(val n: Int = 1, val m: Int = 2)

abstract class Shape @RequiresSchemaVersion(major = 1, minor = 200) constructor(val n: Int)

enum class Level @RequiresSchemaVersion(major = 1, minor = 200) constructor(val n: Int = 0) {
    LOW,
    HIGH(3),
    BODY(4) {
        override fun toString() = "body"
    },
}

fun use(host: Host, sam: Sam, boxed: Boxed) {
    imported()
    aliased()
    reified("a")
    mangled(Id(3))
    renamed()
    synthetic()
    internals()
    privates()
    3.extension()
    generics(3)
    generics<Int>(3)
    vararg(1, 2)
    deprecated()
    recursive(3)
    unannotated(3)
    unannotated("a")
    Singleton.member()
    Singleton.static()
    host.internals()
    host.mangled(Id(3))
    host()
    host.invoke()
    Host.member()
    Host.static()
    Host(3)
    sam.call()
    boxed.member()
    Boxed(3)
    Data()
    Data(3)
    Data(3).copy(n = 4)
    Optional()
    Optional(1)
    Optional(1, 2)
    object : Shape(3) {}
}

suspend fun suspended() {
    suspending()
}

fun locals() {
    @RequiresSchemaVersion(major = 1, minor = 200)
    fun local() = 1
    local()

    class Local @RequiresSchemaVersion(major = 1, minor = 200) constructor() {
        @RequiresSchemaVersion(major = 1, minor = 200)
        fun member() = 1
    }
    Local().member()

    val o = object {
        @RequiresSchemaVersion(major = 1, minor = 200)
        fun member() = 1
    }
    o.member()

    @RequiresSchemaVersion(major = 1, minor = 200)
    val f = { 1 }
    f()
}
