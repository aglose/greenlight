package test

import android.os.Build
import android.os.Build.VERSION.SDK_INT
import android.os.Build.VERSION_CODES
import android.os.Build.VERSION_CODES.TIRAMISU
import androidx.annotation.RequiresApi
import androidx.wear.protolayout.expression.DynamicBuilders.DynamicString
import androidx.wear.protolayout.expression.PlatformHealthSources
import androidx.wear.protolayout.expression.RequiresSchemaVersion

@RequiresSchemaVersion(major = 1, minor = 200)
fun heartRate(): DynamicString = PlatformHealthSources.heartRateBpm().format()

@RequiresSchemaVersion(major = 1, minor = 300)
fun weighted(n: Int = 1, f: () -> Int = { 1 }) = n

@RequiresSchemaVersion(major = 1, minor = 401)
fun newest() = 1

@RequiresSchemaVersion(major = 1, minor = 601)
fun future() = 1

@RequiresSchemaVersion(major = 1, minor = -5)
fun negative() = 1

@RequiresSchemaVersion(major = 0, minor = 200)
fun zero() = 1

@RequiresSchemaVersion(major = 2, minor = 100)
fun majorTwo() = 1

class Tile(val large: Boolean) {
    private val supported = SDK_INT >= VERSION_CODES.TIRAMISU
    private val supportedGetter get() = SDK_INT >= TIRAMISU

    fun codes() {
        if (SDK_INT >= VERSION_CODES.TIRAMISU) heartRate()
        if (SDK_INT >= TIRAMISU) heartRate()
        if (Build.VERSION.SDK_INT > Build.VERSION_CODES.S_V2) heartRate()
        if (Build.VERSION.SDK_INT > Build.VERSION_CODES.S) heartRate()
        if (VERSION_CODES.TIRAMISU <= SDK_INT) heartRate()
        if (SDK_INT == 33) heartRate()
        if (SDK_INT != 33) heartRate()
        if (SDK_INT >= VERSION_CODES.UPSIDE_DOWN_CAKE) weighted()
        if (SDK_INT >= VERSION_CODES.BAKLAVA) newest()
        if (SDK_INT >= 37) newest()
        if (SDK_INT >= 99) future()
        if (SDK_INT >= 33) negative()
        if (SDK_INT >= 33) majorTwo()
        if (large) majorTwo()
        zero()
        negative()
        future()
    }

    fun members() {
        if (supported) heartRate()
        if (this.supported) heartRate()
        if (supportedGetter) heartRate()
        if (!supported) return
        heartRate()
    }

    fun expression() = if (SDK_INT >= 33) heartRate() else null

    fun expressionElse() = if (SDK_INT < 33) null else heartRate()

    fun arguments() {
        weighted(weighted()) { weighted() }
        weighted(n = weighted(), f = { weighted() })
        weighted(if (SDK_INT >= 34) weighted() else 0)
        listOf(heartRate(), heartRate()).also { it.first() }.map { heartRate() }
    }

    fun takeIf() {
        3.takeIf { SDK_INT >= 33 }?.let { heartRate() }
        val a = SDK_INT.let { if (it >= 33) heartRate() else null }
        val b = heartRate().takeIf { SDK_INT >= 33 }
    }

    fun loops(all: List<Int>) {
        for (x in all) {
            if (SDK_INT < 33) break
            heartRate()
        }
        all.forEach {
            if (SDK_INT < 33) return@forEach
            heartRate()
        }
        while (SDK_INT >= 33) heartRate()
        do {
            heartRate()
        } while (SDK_INT >= 33)
    }

    fun nested() {
        if (SDK_INT >= 33) {
            if (SDK_INT >= 34) weighted() else heartRate()
            if (large) heartRate() else weighted()
        }
        if (SDK_INT >= 31) {
            if (SDK_INT < 33) heartRate()
            heartRate()
        }
        check(SDK_INT >= 33)
        heartRate()
        require(SDK_INT >= 34) { "a" }
        weighted()
    }

    fun elseReturn(): Int {
        if (SDK_INT >= 33) {
            heartRate()
            return 1
        }
        heartRate()
        return when {
            SDK_INT >= 34 && large -> weighted()
            large && SDK_INT < 34 -> weighted()
            else -> weighted()
        }
    }

    @RequiresApi(TIRAMISU)
    fun constant() = heartRate()

    @RequiresApi(VERSION_CODES.UPSIDE_DOWN_CAKE)
    inner class Newer {
        val a = weighted()
        val b by lazy { newest() }

        fun f() = object : Runnable {
            override fun run() {
                weighted()
                newest()
            }
        }
    }

    companion object {
        val SHARED = weighted()

        @RequiresApi(34)
        fun of() = weighted()
    }
}

abstract class Layout {
    @RequiresSchemaVersion(major = 1, minor = 200)
    abstract fun render(): Int

    @RequiresSchemaVersion(major = 1, minor = 300)
    protected open fun fallback() = 1

    fun all() = render() + fallback()
}

interface Named {
    @RequiresSchemaVersion(major = 1, minor = 300)
    fun fallbackName() = "a"
}

class Main : Layout(), Named {
    override fun render() = fallback()

    override fun fallbackName() = super.fallbackName() + super<Named>.fallbackName()

    fun use(l: Layout, n: Named) {
        l.render()
        render()
        n.fallbackName()
        fallbackName()
        super.fallback()
        l.run { render() }
        with(n) { fallbackName() }
        n.let(Named::fallbackName)
        arrayOf(l).forEach { it.render() }
        (l as Main).render()
        if (n is Main) n.fallbackName()
    }
}

class Generic<T>(val t: T) {
    @RequiresSchemaVersion(major = 1, minor = 200)
    fun <R> convert(f: (T) -> R): R = f(t)

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun List<T>.inside() = size

    fun use() {
        convert { it.toString() }
        convert<String> { "a" }
        listOf(t).inside()
    }
}

fun useGeneric() {
    Generic(3).convert { it + 1 }
    Generic("a").convert { it.length }.toString()
}

@get:RequiresSchemaVersion(major = 1, minor = 200)
val annotatedGetter: () -> Int = { 1 }

fun callsGetter() {
    annotatedGetter()
    annotatedGetter.invoke()
}
