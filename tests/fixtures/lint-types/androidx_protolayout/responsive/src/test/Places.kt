package test

import androidx.wear.protolayout.material.layouts.PrimaryLayout
import androidx.wear.protolayout.material.layouts.PrimaryLayout.Builder
import androidx.wear.protolayout.material.layouts.EdgeContentLayout as Edge

typealias LayoutBuilder = PrimaryLayout.Builder

interface Maker {
    fun make(): PrimaryLayout
}

open class Base(val b: PrimaryLayout.Builder)

class Derived : Base(PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true))

class DerivedPlain : Base(PrimaryLayout.Builder(params))

class Places(val given: PrimaryLayout.Builder = PrimaryLayout.Builder(params)) {
    val lazily by lazy { PrimaryLayout.Builder(params).build() }
    val lazilySet by lazy { PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true).build() }
    val field = PrimaryLayout.Builder(params)

    val getter: PrimaryLayout
        get() = PrimaryLayout.Builder(params).build()

    val getterSet: PrimaryLayout
        get() {
            val b = PrimaryLayout.Builder(params)
            b.setResponsiveContentInsetEnabled(true)
            return b.build()
        }

    init {
        field.setResponsiveContentInsetEnabled(true)
        val inInit = PrimaryLayout.Builder(params)
        inInit.build()
    }

    constructor(n: Int) : this(PrimaryLayout.Builder(params)) {
        PrimaryLayout.Builder(params).build()
    }

    fun useField() {
        field.setResponsiveContentInsetEnabled(true)
    }

    fun default(b: PrimaryLayout.Builder = PrimaryLayout.Builder(params)) {
        b.setResponsiveContentInsetEnabled(true)
    }

    fun local() {
        fun make() = PrimaryLayout.Builder(params)
        make().setResponsiveContentInsetEnabled(true)
        fun makeSet() = PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true)
        makeSet()
    }

    companion object {
        val shared = PrimaryLayout.Builder(params)
        val sharedSet = PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true)
    }
}

object Holder {
    val maker = object : Maker {
        override fun make(): PrimaryLayout {
            val b = PrimaryLayout.Builder(params)
            b.setResponsiveContentInsetEnabled(true)
            return b.build()
        }

        fun other(): PrimaryLayout {
            return PrimaryLayout.Builder(params).build()
        }
    }
}

enum class Kinds(val b: PrimaryLayout.Builder) {
    ONE(PrimaryLayout.Builder(params)),
    TWO(PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true)),
    THREE(PrimaryLayout.Builder(params)) {
        fun again() = PrimaryLayout.Builder(params)
    },
}

fun names() {
    Builder(params).build()
    LayoutBuilder(params).build()
    Edge.Builder(params).build()
    androidx.wear.protolayout.material.layouts.PrimaryLayout.Builder(params).build()
    androidx.wear.protolayout.material.layouts.PrimaryLayout.Builder(params).setResponsiveContentInsetEnabled(true).build()
    val make = ::Builder
    make(params).build()
    (PrimaryLayout.Builder(params)).build()
    (PrimaryLayout.Builder(params)).setResponsiveContentInsetEnabled(true)
    PrimaryLayout
        .Builder(params)
        .build()
}

@Suppress("ProtoLayoutPrimaryLayoutResponsive")
fun suppressed() = PrimaryLayout.Builder(params).build()

fun String.member() = Mine.Builder().build()

class Mine {
    class Builder {
        fun build() = Mine()
    }
}
