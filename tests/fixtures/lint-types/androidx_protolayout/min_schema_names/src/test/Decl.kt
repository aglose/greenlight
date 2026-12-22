package test

import androidx.wear.protolayout.expression.RequiresSchemaVersion

@RequiresSchemaVersion(major = 1, minor = 200)
fun need() = 1

@RequiresSchemaVersion(major = 1, minor = 200)
fun need(a: Int) = a

fun need(a: String) = a

@JvmInline
value class Id(val n: Int)

typealias IdAlias = Id

@RequiresSchemaVersion(major = 1, minor = 200)
fun <T : Id> bounded(t: T) = 1

@RequiresSchemaVersion(major = 1, minor = 200)
fun <T : Comparable<T>> boundedPlain(t: T) = 1

@RequiresSchemaVersion(major = 1, minor = 200)
fun nullableId(t: Id?) = 1

@RequiresSchemaVersion(major = 1, minor = 200)
fun aliasId(t: IdAlias) = 1

@RequiresSchemaVersion(major = 1, minor = 200)
fun listOfId(t: List<Id>) = 1

@RequiresSchemaVersion(major = 1, minor = 200)
fun arrayOfId(t: Array<Id>) = 1

@RequiresSchemaVersion(major = 1, minor = 200)
fun fnOfId(t: (Id) -> Unit) = 1

@RequiresSchemaVersion(major = 1, minor = 200)
fun returnsId(): Id = Id(3)

@RequiresSchemaVersion(major = 1, minor = 200)
fun returnsIdInferred() = Id(3)

@RequiresSchemaVersion(major = 1, minor = 200)
fun duration(d: kotlin.time.Duration) = 1

@RequiresSchemaVersion(major = 1, minor = 200)
fun uint(d: UInt) = 1

@RequiresSchemaVersion(major = 1, minor = 200)
fun uints(vararg d: UInt) = 1

@RequiresSchemaVersion(major = 1, minor = 200)
fun intVararg(vararg d: Int) = 1

@RequiresSchemaVersion(major = 1, minor = 200)
fun result(d: Result<Int>) = 1

@RequiresSchemaVersion(major = 1, minor = 200)
fun returnsResult(): Result<Int> = Result.success(1)

@RequiresSchemaVersion(major = 1, minor = 200)
suspend fun suspendId(d: Id) = 1

@RequiresSchemaVersion(major = 1, minor = 200)
suspend fun suspendReturns(): Id = Id(3)

@RequiresSchemaVersion(major = 1, minor = 200)
suspend fun suspendPlain(f: suspend () -> Unit) = 1

@RequiresSchemaVersion(major = 1, minor = 200)
fun nothing(): Nothing = throw IllegalStateException()

@RequiresSchemaVersion(major = 1, minor = 200)
fun Id.onId() = 1

@RequiresSchemaVersion(major = 1, minor = 200)
inline fun inlineLambda(crossinline f: () -> Unit) = 1

@RequiresSchemaVersion(major = 1, minor = 200)
@PublishedApi
internal fun published() = 1

class IdCtor @RequiresSchemaVersion(major = 1, minor = 200) constructor(val id: Id)

class IdCtorDefault @RequiresSchemaVersion(major = 1, minor = 200) constructor(val id: Id = Id(1))

open class Holder {
    @RequiresSchemaVersion(major = 1, minor = 200)
    fun id(): Id = Id(1)

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun idInferred() = Id(1)

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun ids(): List<Id> = listOf()

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun <T : Id> bounded(t: T) = 1

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun result(): Result<Int> = Result.success(1)

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun duration() = kotlin.time.Duration.ZERO

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun uint() = 3u

    @RequiresSchemaVersion(major = 1, minor = 200)
    protected fun prot() = 1

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun <T> T.ext() = 1

    fun use(o: Any) {
        id(); idInferred(); ids(); bounded(Id(1)); result(); duration(); uint(); prot(); o.ext()
    }

    inner class In @RequiresSchemaVersion(major = 1, minor = 200) constructor(val n: Int = 1) {
        fun f() = prot()
        fun g() = this@Holder.prot()
    }
}

interface Api {
    @RequiresSchemaVersion(major = 1, minor = 200)
    fun api(): Int

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun apiDefault() = 1
}

class ApiImpl : Api {
    override fun api() = 1
}

class ByApi(private val a: Api) : Api by a

class ByApiOverride(private val a: Api) : Api by a {
    override fun apiDefault() = 2
}

interface ApiB {
    @RequiresSchemaVersion(major = 1, minor = 300)
    fun api(): Int
}

abstract class Both : Api, ApiB

class BothImpl : Api, ApiB {
    override fun api() = 1
}

abstract class Middle : Api {
    abstract override fun api(): Int
}

class Bottom : Middle() {
    override fun api() = 1
}

interface Gen<T> {
    @RequiresSchemaVersion(major = 1, minor = 200)
    fun gen(t: T): T
}

class GenString : Gen<String> {
    override fun gen(t: String) = t
    fun gen(t: Int) = t
}

enum class E {
    @RequiresSchemaVersion(major = 1, minor = 200)
    A {
        override fun f() = 1
    },
    B;

    @RequiresSchemaVersion(major = 1, minor = 200)
    open fun f() = 0
}

fun useDecl(h: Holder, by: ByApi, by2: ByApiOverride, both: Both, bi: BothImpl, b: Bottom, g: GenString, m: Middle, gen: Gen<Int>) {
    need(); need(1); need("a")
    bounded(Id(1)); boundedPlain(1); nullableId(null); aliasId(Id(1)); listOfId(listOf()); arrayOfId(arrayOf()); fnOfId {}
    returnsId(); returnsIdInferred()
    duration(kotlin.time.Duration.ZERO); uint(1u); uints(1u); intVararg(1); intVararg(*intArrayOf(1)); result(Result.success(1)); returnsResult()
    Id(1).onId()
    inlineLambda { }
    published()
    IdCtor(Id(1)); IdCtorDefault(); IdCtorDefault(Id(1))
    h.id(); h.idInferred(); h.ids(); h.bounded(Id(1)); h.result(); h.duration(); h.uint()
    h.In(); h.In(1)
    by.api(); by.apiDefault(); by2.api(); by2.apiDefault()
    both.api()
    bi.api()
    b.api(); m.api(); b.apiDefault()
    g.gen("a"); g.gen(1); gen.gen(1)
    E.A.f(); E.B.f()
    ApiImpl().apiDefault()
    nothing()
}

suspend fun useSuspend() {
    suspendId(Id(1)); suspendReturns(); suspendPlain { need() }
}
