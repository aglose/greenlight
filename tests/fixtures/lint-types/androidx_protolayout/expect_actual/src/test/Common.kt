package test

import androidx.wear.protolayout.expression.RequiresSchemaVersion

@RequiresSchemaVersion(major = 1, minor = 200) fun need() = 1

interface Service {
    @RequiresSchemaVersion(major = 1, minor = 500) fun update(n: Int): Int
}

expect fun Service(name: String): Service

expect class Expected(n: Int = need()) {
    fun f(n: Int = need()): Int
}

class Caller {
    private val service = Service("a")

    fun f() = service.update(1)
}

fun plain() = need()
