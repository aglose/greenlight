package test.pkg

import androidx.annotation.GuardedBy
import java.util.Optional
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executors
import kotlin.concurrent.thread
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

inline fun inlined(block: () -> Unit) = block()
inline fun two(first: () -> Unit, second: () -> Unit) { first(); second() }
inline fun mixed(a: Int, noinline first: () -> Unit, crossinline second: () -> Unit, third: () -> Unit) { first(); second(); third() }
inline fun withDefault(a: Int = 1, noinline first: () -> Unit = {}, second: () -> Unit) { second() }
inline fun Any.extension(block: Any.() -> Unit) = block()
inline fun consume(value: Int, block: (Int) -> Unit) = block(value)
fun plain(block: () -> Unit) = block()
fun plainValue(value: Int, block: () -> Unit) = block()
fun <T> receiver(value: T, block: T.() -> Unit) = value.block()
fun interface Sam { fun run() }
fun takesSam(sam: Sam) {}

class Lambdas {
    private val lock = Any()

    @GuardedBy("lock") private var x = 0
    @GuardedBy("lock") private val list = mutableListOf(1)
    @GuardedBy("lock") private val map = HashMap<String, Int>()
    @GuardedBy("lock") private fun f(): Int = 1
    private val free = mutableListOf(1)
    private val freeMap = HashMap<String, Int>()
    private val executor = Executors.newSingleThreadExecutor()

    fun kotlinInline() {
        synchronized(lock) {
            inlined { x++ }
            two({ x++ }, { x++ })
            mixed(x, { x++ }, { x++ }, { x++ })
            mixed(1, first = { x++ }, second = { x++ }) { x++ }
            mixed(1, third = { x++ }, first = { x++ }, second = { x++ })
            withDefault { x++ }
            withDefault(1) { x++ }
            withDefault(1, {}) { x++ }
            withDefault(second = { x++ })
            free.extension { x++ }
            consume(x) { x++ }
            free.forEach { x++ }
            free.forEach { v -> x += v }
            free.map { x }.filter { x > 0 }
            free.let { x }
            run { x++ }
            with(free) { x++ }
            apply { x++ }
            also { x++ }
            takeIf { x > 0 }
            repeat(3) { x++ }
            buildList { add(x) }
            runCatching { x++ }
            free.any { it == x }
            free.sumOf { x }
            free.getOrElse(1) { x }
            freeMap.getOrPut("") { x }
            free.sortedBy { x }
            free.joinToString { "$x" }
            listOf(1).asSequence().map { x }
        }
    }

    fun notInline() {
        synchronized(lock) {
            plain { x++ }
            plainValue(x) { x++ }
            receiver(free) { x++ }
            takesSam { x++ }
            takesSam(Sam { x++ })
            thread { x++ }
            Thread { x++ }.start()
            executor.execute { x++ }
            executor.submit { x++ }
            Runnable { x++ }.run()
            sequence { yield(x) }
            val a = { x++ }
            a()
            val b = fun() { x++ }
            plain(fun() { x++ })
            lazy { x }
            inlined(fun() { x++ })
            inlined({ x++ })
            inlined(({ x++ }))
            inlined(label@{ x++ })
            inlined label@{ x++ }
            plain(::f)
        }
    }

    fun immediate(optional: Optional<Int>, concurrent: ConcurrentHashMap<String, Int>) {
        synchronized(lock) {
            optional.ifPresent { x++ }
            optional.map { x }
            optional.orElseGet { x }
            optional.isPresent
            freeMap.forEach { (k, v) -> x++ }
            freeMap.forEach { k, v -> x++ }
            freeMap.computeIfAbsent("") { x }
            freeMap.computeIfPresent("") { k, v -> x }
            freeMap.compute("") { k, v -> x }
            freeMap.merge("", 1) { a, b -> x }
            concurrent.computeIfAbsent("") { x }
            free.replaceAll { x }
            free.removeIf { it == x }
            free.iterator().forEachRemaining { x++ }
            free.stream().forEach { x++ }
        }
        optional.ifPresent { x++ }
        optional.ifPresent(list::add)
        freeMap.computeIfAbsent("$x") { x }
    }

    suspend fun coroutines(scope: CoroutineScope) {
        synchronized(lock) {
            scope.launch { x++ }
        }
        withContext(Dispatchers.IO) { x++ }
        withContext(Dispatchers.IO) { synchronized(lock) { x++ } }
        coroutineScope {
            launch { synchronized(lock) { x++ } }
        }
    }

    fun arguments() {
        inlined { x++ }
        consume(x) { x++ }
        consume(x) { }
        consume(f()) { }
        plainValue(x) { }
        plainValue(f()) { x++ }
        list.forEach { }
        list.forEach { println(x) }
        list.map { it }.map { it }
        x.let { }
        with(x) { }
        with(list) { add(1) }
        repeat(x) { }
        mixed(x, {}, {}, {})
        synchronized(list) { }
        synchronized(f()) { x++ }
        x.coerceAtLeast(x)
        println(x + x)
        list.fold(x) { a, b -> a + b }
    }

    fun locals() {
        synchronized(lock) {
            fun local() { x++ }
            local()
            val o = object : Runnable {
                override fun run() { x++ }
            }
            class C { fun g() { x++ } }
        }
    }

    fun lambdaCallsLock() {
        plain { synchronized(lock) { x++ } }
        val a = { synchronized(lock) { x++ } }
        plain { x++ }
        inlined { synchronized(lock) { x++ } }
    }

    val initializer = object : Runnable {
        val y = x
        override fun run() { x++ }
    }

    private val handler = Runnable { x++ }
}
