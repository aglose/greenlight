package test.pkg

import android.app.AlertDialog
import android.content.Context
import android.os.Handler
import android.os.Looper
import android.view.View
import androidx.annotation.GuardedBy
import java.util.Collections
import java.util.Objects
import java.util.Optional
import java.util.OptionalInt
import java.util.PriorityQueue
import java.util.TreeMap
import java.util.concurrent.Callable
import java.util.concurrent.CompletableFuture
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicReference
import java.util.function.Consumer
import java.util.stream.Stream
import kotlin.concurrent.thread
import kotlin.system.measureTimeMillis
import kotlin.time.measureTime
import kotlin.time.measureTimedValue
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*

fun interface Sam { fun call(): Int }
class Ctor(val n: Int = 0, val b: () -> Int) { constructor(b: () -> Int, n: Int) : this(n, b) }

inline fun ownInline(n: Int = 0, b: () -> Int) = b() + n
inline fun ownNoinline(noinline b: () -> Int) = b
inline fun ownCrossinline(crossinline b: () -> Int) = Runnable { b() }
inline fun ownTwo(a: () -> Int, noinline b: () -> Int) = a() + b()
inline fun ownVararg(vararg n: Int, b: () -> Int) = b() + n.size
fun ownVararg(vararg b: () -> Int) = b.size
inline fun ownNullable(noinline b: (() -> Unit)?) = b?.invoke()
inline fun ownExt(b: () -> Int) = b()
inline fun String.ownExt(b: () -> Int) = b()
inline fun String.ownExt2(n: Int, b: () -> Int) = b() + n
inline fun <reified T> ownGeneric(b: () -> T) = b() is T
inline fun ownReceiver(b: String.() -> Int) = "".b()
fun own(n: Int = 0, b: () -> Int) = b() + n
fun ownReturning(n: Int): (Int) -> Int = { it + n }
fun ownSam(s: Sam) = s.call()

class Calls(private val scope: CoroutineScope, private val handler: Handler, private val view: View, private val context: Context) {
    @GuardedBy("this") private var x = 0
    private val ownFunction: (Int) -> Int = { it }
    private suspend inline fun ownSuspend(b: () -> Int) = b()

    suspend fun held() {
        synchronized(this) {
            listOf(1).joinToString { "$x" }
            listOf(1).joinToString(",", "$x") { "$x" }
            listOf(1).sortedWith(compareBy { x })
            listOf(1).sortedWith(compareBy({ x }, { x }))
            listOf(1).sortedWith(Comparator { a, b -> x })
            listOf(1).sortedBy { x }
            listOf(1).sortedByDescending { it + x }
            listOf(1).fold(x) { a, b -> x }
            listOf(1).foldIndexed(x) { i, a, b -> x }
            listOf(1).reduce { a, b -> x }
            listOf(1).getOrElse(x) { x }
            listOf(1).ifEmpty { listOf(x) }
            listOf(1).groupingBy { x }.eachCount()
            listOf(1).groupBy({ x }, { x })
            listOf(1).groupBy { x }
            listOf(1).associateWith { x }
            listOf(1).associateBy({ x }) { x }
            listOf(1).zip(listOf(x)) { a, b -> x }
            listOf(1).windowed(x) { x }
            listOf(1).windowed(2, 1, true) { x }
            listOf(1).chunked(x) { x }
            listOf(1).maxByOrNull { x }
            listOf(1).minOf { x }
            listOf(1).partition { it == x }
            listOf(1).takeWhile { it == x }
            listOf(1).any { it == x }
            listOf(1).none { it == x }
            listOf(1).all { it == x }
            listOf(1).indexOfFirst { it == x }
            listOf(1).firstOrNull { it == x }
            listOf(1).binarySearch { x }
            listOf(1).onEach { x }
            listOf(1).forEachIndexed { i, _ -> x }
            listOf(1).mapNotNull { x }
            listOf(1).flatMap { listOf(x) }
            listOf(1).filterIsInstance<Int>().forEach { x }
            listOf(1).withIndex().forEach { x }
            listOf(1).asSequence().map { x }.toList()
            listOf(1).asSequence().filter { it == x }.any { it == x }
            arrayOf(1).map { x }
            intArrayOf(1).map { x }
            arrayOf(1).sortBy { x }
            mutableListOf(1).removeAll { it == x }
            mutableListOf(1).sortWith { a, b -> x }
            mapOf(1 to x).map { x }
            mapOf(1 to 1).mapValues { x }
            mapOf(1 to 1).filterKeys { it == x }
            mapOf(1 to 1).forEach { x }
            mapOf(1 to 1).getOrElse(x) { x }
            mutableMapOf(1 to 1).getOrPut(x) { x }
            "a".map { x }
            "a".let { x }
            "a".ifBlank { "$x" }
            "a".filter { it.code == x }
            "a".replace(Regex("a")) { "$x" }
            Regex("a").replace("a") { "$x" }
            Regex("a").replace(input = "a", transform = { "$x" })
            "a".run { x }
            with(x) { x }
            with("a") { length + x }
            run { x }
            run({ x })
            run(fun(): Int { return x })
            repeat(x) { x }
            repeat(times = 1, action = { x })
            runCatching { x }.map { x }
            runCatching { x }.onSuccess { x }.recover { x }.fold({ x }, { x })
            x.also { x }
            x.apply { x }
            x.takeIf { it == x }
            x.takeUnless { it == x }
            lazy { x }
            lazy(LazyThreadSafetyMode.NONE) { x }
            lazy(this) { x }
            require(x == 1) { "$x" }
            check(x == 1) { "$x" }
            requireNotNull(x) { "$x" }
            buildString { append(x) }
            buildString(x) { append(x) }
            buildList { add(x) }
            buildMap<Int, Int> { put(x, x) }
            Array(x) { x }
            List(x) { x }
            MutableList(1) { x }
            IntArray(1) { x }
            generateSequence { x }
            generateSequence(x) { x }
            sequence { yield(x) }
            iterator { yield(x) }
            Sequence { listOf(x).iterator() }
            Iterable { listOf(x).iterator() }
            measureTimeMillis { x }
            measureTime { x }
            measureTimedValue { x }
            thread { x }
            thread(start = x == 1) { x }
            thread(name = "$x", block = { x })
            Thread { x }
            Thread({ x }, "$x")
            Runnable { x }
            Callable { x }
            Comparator<Int> { a, b -> x }
            "a".byteInputStream().use { x }
            "a".reader().useLines { x }
            StringBuilder().apply { append(x) }.append(x)
            AtomicInteger(x).updateAndGet { x }
            AtomicInteger().getAndUpdate { x }
            AtomicInteger().accumulateAndGet(x) { a, b -> x }
            AtomicReference(1).updateAndGet { x }
            ThreadLocal.withInitial { x }
            CompletableFuture.supplyAsync { x }
            CompletableFuture.supplyAsync { x }.thenApply { x }
            Comparator.comparing<Int, Int> { x }
            Collections.sort(mutableListOf(1)) { a, b -> x }
            Objects.requireNonNull(x) { "$x" }
            Optional.of(1).map { x }
            Optional.of(1).map { x }.filter { it == x }
            Optional.of(x).ifPresent { x }
            Optional.of(1).orElseGet { x }
            Optional.of(1).ifPresent(Consumer { x })
            OptionalInt.of(1).ifPresent { x }
            Stream.of(1).map { x }.filter { it == x }.forEach { x }
            ArrayList<Int>().forEach { x }
            ArrayList<Int>().removeIf { it == x }
            ArrayList<Int>().replaceAll { x }
            HashMap<Int, Int>().forEach { (a, b) -> x }
            HashMap<Int, Int>().forEach { a, b -> x }
            HashMap<Int, Int>().compute(1) { a, b -> x }
            HashMap<Int, Int>().computeIfAbsent(x) { x }
            HashMap<Int, Int>().merge(1, x) { a, b -> x }
            HashMap<Int, Int>().replaceAll { a, b -> x }
            ConcurrentHashMap<Int, Int>().computeIfAbsent(1) { x }
            ConcurrentHashMap<Int, Int>().compute(1) { a, b -> x }
            ConcurrentHashMap<Int, Int>().getOrPut(1) { x }
            ConcurrentHashMap<Int, Int>().forEach { a, b -> x }
            TreeMap<Int, Int> { a, b -> x }
            PriorityQueue<Int> { a, b -> x }
            ArrayList<Int>().iterator().forEach { x }
            ArrayList<Int>().stream().map { x }
            handler.post { x }
            handler.postDelayed({ x }, x.toLong())
            view.setOnClickListener { x }
            view.post { x }
            Handler(Looper.getMainLooper()) { x == 1 }
            AlertDialog.Builder(context).setPositiveButton("$x") { _, _ -> x }
            scope.launch { x }
            scope.launch(Dispatchers.IO) { x }
            scope.launch(start = CoroutineStart.LAZY) { x }
            scope.async { x }
            runBlocking { x }
            flow { emit(x) }.map { x }.onEach { x }.catch { x }
            flowOf(1).filter { it == x }.launchIn(scope)
            callbackFlow<Int> { trySend(x) }
            channelFlow<Int> { send(x) }
            MutableStateFlow(x).update { x }
            MutableStateFlow(1).updateAndGet { x }
            CoroutineExceptionHandler { _, _ -> x }
            object : Runnable { override fun run() { x } }
            own { x }
            own(x) { x }
            ownInline { x }
            ownInline(x) { x }
            ownInline(b = { x }, n = x)
            ownNoinline { x }
            ownCrossinline { x }
            ownTwo({ x }) { x }
            ownTwo(b = { x }, a = { x })
            ownVararg(x, x) { x }
            ownVararg { x }
            ownVararg({ x }, { x })
            ownNullable { x }
            ownNullable(null)
            ownNullable(fun() { x })
            ownSuspend { x }
            ownExt { x }
            "a".ownExt { x }
            "a".ownExt2(x) { x }
            ownGeneric<Int> { x }
            ownReceiver { x + length }
            ownReceiver { this@Calls.x }
            ownReturning(x)(x)
            ownReturning(x).invoke(x)
            Sam { x }
            Sam({ x })
            ownSam { x }
            ownSam(Sam { x })
            Ctor { x }
            Ctor(x) { x }
            Ctor({ x }, x)
            (ownFunction)(x)
            ownFunction(x)
            ownFunction.invoke(x)
            listOf(1).map(ownFunction)
            listOf(1).forEach(::println)
            listOf(x).map(Int::toString)
        }
    }

    suspend fun free() {
        listOf(1).joinToString { "$x" }
        listOf(1).joinToString(",", "$x") { "$x" }
        listOf(1).sortedWith(compareBy { x })
        listOf(1).sortedWith(compareBy({ x }, { x }))
        listOf(1).sortedWith(Comparator { a, b -> x })
        listOf(1).sortedBy { x }
        listOf(1).sortedByDescending { it + x }
        listOf(1).fold(x) { a, b -> x }
        listOf(1).foldIndexed(x) { i, a, b -> x }
        listOf(1).reduce { a, b -> x }
        listOf(1).getOrElse(x) { x }
        listOf(1).ifEmpty { listOf(x) }
        listOf(1).groupingBy { x }.eachCount()
        listOf(1).groupBy({ x }, { x })
        listOf(1).groupBy { x }
        listOf(1).associateWith { x }
        listOf(1).associateBy({ x }) { x }
        listOf(1).zip(listOf(x)) { a, b -> x }
        listOf(1).windowed(x) { x }
        listOf(1).windowed(2, 1, true) { x }
        listOf(1).chunked(x) { x }
        listOf(1).maxByOrNull { x }
        listOf(1).minOf { x }
        listOf(1).partition { it == x }
        listOf(1).takeWhile { it == x }
        listOf(1).any { it == x }
        listOf(1).none { it == x }
        listOf(1).all { it == x }
        listOf(1).indexOfFirst { it == x }
        listOf(1).firstOrNull { it == x }
        listOf(1).binarySearch { x }
        listOf(1).onEach { x }
        listOf(1).forEachIndexed { i, _ -> x }
        listOf(1).mapNotNull { x }
        listOf(1).flatMap { listOf(x) }
        listOf(1).filterIsInstance<Int>().forEach { x }
        listOf(1).withIndex().forEach { x }
        listOf(1).asSequence().map { x }.toList()
        listOf(1).asSequence().filter { it == x }.any { it == x }
        arrayOf(1).map { x }
        intArrayOf(1).map { x }
        arrayOf(1).sortBy { x }
        mutableListOf(1).removeAll { it == x }
        mutableListOf(1).sortWith { a, b -> x }
        mapOf(1 to x).map { x }
        mapOf(1 to 1).mapValues { x }
        mapOf(1 to 1).filterKeys { it == x }
        mapOf(1 to 1).forEach { x }
        mapOf(1 to 1).getOrElse(x) { x }
        mutableMapOf(1 to 1).getOrPut(x) { x }
        "a".map { x }
        "a".let { x }
        "a".ifBlank { "$x" }
        "a".filter { it.code == x }
        "a".replace(Regex("a")) { "$x" }
        Regex("a").replace("a") { "$x" }
        Regex("a").replace(input = "a", transform = { "$x" })
        "a".run { x }
        with(x) { x }
        with("a") { length + x }
        run { x }
        run({ x })
        run(fun(): Int { return x })
        repeat(x) { x }
        repeat(times = 1, action = { x })
        runCatching { x }.map { x }
        runCatching { x }.onSuccess { x }.recover { x }.fold({ x }, { x })
        x.also { x }
        x.apply { x }
        x.takeIf { it == x }
        x.takeUnless { it == x }
        lazy { x }
        lazy(LazyThreadSafetyMode.NONE) { x }
        lazy(this) { x }
        require(x == 1) { "$x" }
        check(x == 1) { "$x" }
        requireNotNull(x) { "$x" }
        buildString { append(x) }
        buildString(x) { append(x) }
        buildList { add(x) }
        buildMap<Int, Int> { put(x, x) }
        Array(x) { x }
        List(x) { x }
        MutableList(1) { x }
        IntArray(1) { x }
        generateSequence { x }
        generateSequence(x) { x }
        sequence { yield(x) }
        iterator { yield(x) }
        Sequence { listOf(x).iterator() }
        Iterable { listOf(x).iterator() }
        measureTimeMillis { x }
        measureTime { x }
        measureTimedValue { x }
        thread { x }
        thread(start = x == 1) { x }
        thread(name = "$x", block = { x })
        Thread { x }
        Thread({ x }, "$x")
        Runnable { x }
        Callable { x }
        Comparator<Int> { a, b -> x }
        "a".byteInputStream().use { x }
        "a".reader().useLines { x }
        StringBuilder().apply { append(x) }.append(x)
        AtomicInteger(x).updateAndGet { x }
        AtomicInteger().getAndUpdate { x }
        AtomicInteger().accumulateAndGet(x) { a, b -> x }
        AtomicReference(1).updateAndGet { x }
        ThreadLocal.withInitial { x }
        CompletableFuture.supplyAsync { x }
        CompletableFuture.supplyAsync { x }.thenApply { x }
        Comparator.comparing<Int, Int> { x }
        Collections.sort(mutableListOf(1)) { a, b -> x }
        Objects.requireNonNull(x) { "$x" }
        Optional.of(1).map { x }
        Optional.of(1).map { x }.filter { it == x }
        Optional.of(x).ifPresent { x }
        Optional.of(1).orElseGet { x }
        Optional.of(1).ifPresent(Consumer { x })
        OptionalInt.of(1).ifPresent { x }
        Stream.of(1).map { x }.filter { it == x }.forEach { x }
        ArrayList<Int>().forEach { x }
        ArrayList<Int>().removeIf { it == x }
        ArrayList<Int>().replaceAll { x }
        HashMap<Int, Int>().forEach { (a, b) -> x }
        HashMap<Int, Int>().forEach { a, b -> x }
        HashMap<Int, Int>().compute(1) { a, b -> x }
        HashMap<Int, Int>().computeIfAbsent(x) { x }
        HashMap<Int, Int>().merge(1, x) { a, b -> x }
        HashMap<Int, Int>().replaceAll { a, b -> x }
        ConcurrentHashMap<Int, Int>().computeIfAbsent(1) { x }
        ConcurrentHashMap<Int, Int>().compute(1) { a, b -> x }
        ConcurrentHashMap<Int, Int>().getOrPut(1) { x }
        ConcurrentHashMap<Int, Int>().forEach { a, b -> x }
        TreeMap<Int, Int> { a, b -> x }
        PriorityQueue<Int> { a, b -> x }
        ArrayList<Int>().iterator().forEach { x }
        ArrayList<Int>().stream().map { x }
        handler.post { x }
        handler.postDelayed({ x }, x.toLong())
        view.setOnClickListener { x }
        view.post { x }
        Handler(Looper.getMainLooper()) { x == 1 }
        AlertDialog.Builder(context).setPositiveButton("$x") { _, _ -> x }
        scope.launch { x }
        scope.launch(Dispatchers.IO) { x }
        scope.launch(start = CoroutineStart.LAZY) { x }
        scope.async { x }
        runBlocking { x }
        flow { emit(x) }.map { x }.onEach { x }.catch { x }
        flowOf(1).filter { it == x }.launchIn(scope)
        callbackFlow<Int> { trySend(x) }
        channelFlow<Int> { send(x) }
        MutableStateFlow(x).update { x }
        MutableStateFlow(1).updateAndGet { x }
        CoroutineExceptionHandler { _, _ -> x }
        object : Runnable { override fun run() { x } }
        own { x }
        own(x) { x }
        ownInline { x }
        ownInline(x) { x }
        ownInline(b = { x }, n = x)
        ownNoinline { x }
        ownCrossinline { x }
        ownTwo({ x }) { x }
        ownTwo(b = { x }, a = { x })
        ownVararg(x, x) { x }
        ownVararg { x }
        ownVararg({ x }, { x })
        ownNullable { x }
        ownNullable(null)
        ownNullable(fun() { x })
        ownSuspend { x }
        ownExt { x }
        "a".ownExt { x }
        "a".ownExt2(x) { x }
        ownGeneric<Int> { x }
        ownReceiver { x + length }
        ownReceiver { this@Calls.x }
        ownReturning(x)(x)
        ownReturning(x).invoke(x)
        Sam { x }
        Sam({ x })
        ownSam { x }
        ownSam(Sam { x })
        Ctor { x }
        Ctor(x) { x }
        Ctor({ x }, x)
        (ownFunction)(x)
        ownFunction(x)
        ownFunction.invoke(x)
        listOf(1).map(ownFunction)
        listOf(1).forEach(::println)
        listOf(x).map(Int::toString)
    }
}
