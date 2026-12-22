package test

import androidx.wear.protolayout.expression.RequiresSchemaVersion

@JvmInline
value class Txt(val s: String)

class TwoCtors @RequiresSchemaVersion(major = 1, minor = 200) constructor(val id: Id) {
    @RequiresSchemaVersion(major = 1, minor = 200)
    constructor(id: Id, n: Int) : this(id)

    @RequiresSchemaVersion(major = 1, minor = 200)
    constructor(id: Txt?) : this(Id(1))

    constructor(n: String) : this(Id(1))
}

open class IdBase @RequiresSchemaVersion(major = 1, minor = 200) constructor(id: Id)

class IdSub : IdBase(Id(1))

class IdSub2 : IdBase {
    constructor() : super(Id(1))
}

val idObject = object : IdBase(Id(1)) {}

class PrivateIdCtor @RequiresSchemaVersion(major = 1, minor = 200) private constructor(val id: Id) {
    companion object {
        fun of() = PrivateIdCtor(Id(1))
    }
}

data class DataId @RequiresSchemaVersion(major = 1, minor = 200) constructor(val id: Id, val t: Txt = Txt("a"))

enum class EnumId @RequiresSchemaVersion(major = 1, minor = 200) constructor(val id: Id) { A(Id(1)) }

sealed class SealedId @RequiresSchemaVersion(major = 1, minor = 200) constructor(val id: Id) { class A : SealedId(Id(1)) }

class Inferred {
    @RequiresSchemaVersion(major = 1, minor = 200)
    fun a() = Id(1)

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun b() = Txt("a")

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun c(n: Int) = if (n > 1) Id(1) else null

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun d() = make()

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun e(id: Id) = id

    @RequiresSchemaVersion(major = 1, minor = 200)
    internal fun f() = Id(1)

    @RequiresSchemaVersion(major = 1, minor = 200)
    private fun g() = Id(1)

    @RequiresSchemaVersion(major = 1, minor = 200)
    suspend fun h() = Id(1)

    @RequiresSchemaVersion(major = 1, minor = 200)
    inline fun i() = Id(1)

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun Int.j() = Id(1)

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun k(): Id? = Id(1)

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun l(): Txt? = null

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun m() = kotlin.time.Duration.ZERO

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun n(): kotlin.time.Duration = kotlin.time.Duration.ZERO

    fun make(): Id = Id(1)

    suspend fun use() {
        a(); b(); c(1); d(); e(Id(1)); f(); g(); h(); i(); 1.j(); k(); l(); m(); n()
        this.a()
        run { a() }
    }

    companion object {
        @RequiresSchemaVersion(major = 1, minor = 200)
        fun a() = Id(1)

        @JvmStatic
        @RequiresSchemaVersion(major = 1, minor = 200)
        fun b() = Id(1)

        @RequiresSchemaVersion(major = 1, minor = 200)
        fun c(): Id = Id(1)
    }
}

object InferredObject {
    @RequiresSchemaVersion(major = 1, minor = 200)
    fun a() = Id(1)
}

interface InferredInterface {
    @RequiresSchemaVersion(major = 1, minor = 200)
    fun a() = Id(1)

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun b(): Id
}

class InferredImpl : InferredInterface {
    override fun a() = Id(2)

    override fun b() = Id(2)
}

fun useValues(i: Inferred, impl: InferredImpl, itf: InferredInterface) {
    TwoCtors(Id(1)); TwoCtors(Id(1), 1); TwoCtors(Txt("a")); TwoCtors("a")
    DataId(Id(1)); DataId(Id(1), Txt("a")); DataId(Id(1)).copy(id = Id(2))
    i.a(); i.b(); i.c(1); i.d(); i.e(Id(1)); i.f(); i.i(); i.k(); i.l(); i.m(); i.n()
    Inferred.a(); Inferred.b(); Inferred.c(); InferredObject.a()
    itf.a(); itf.b(); impl.a(); impl.b()
}
