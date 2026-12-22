package test.pkg.javalambdas

import androidx.collection.SparseArrayCompat
import androidx.collection.mutableObjectListOf
import androidx.collection.mutableScatterMapOf
import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.withStyle
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import java.util.Optional
import java.util.function.Consumer
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.onEach
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

@Composable
fun Use(n: NavController, map: Map<String, NavBackStackEntry>, mm: MutableMap<String, NavBackStackEntry>, list: List<String>, ml: MutableList<String>, flow: Flow<Int>, arr: Array<String>, ints: IntArray) {
    map.forEach { k, v -> n.getBackStackEntry("1") }
    map.forEach { (k, v) -> n.getBackStackEntry("2") }
    map.forEach { e -> n.getBackStackEntry("3") }
    map.forEach { n.getBackStackEntry("4") }
    mm.forEach { k, v -> remember(v) { n.getBackStackEntry("5") } }
    list.forEach(Consumer { n.getBackStackEntry("6") })
    list.forEach { n.getBackStackEntry("7") }
    list.stream().map { n.getBackStackEntry("8") }
    list.stream().forEach { n.getBackStackEntry("9") }
    list.iterator().forEach { n.getBackStackEntry("10") }
    list.iterator().forEachRemaining { n.getBackStackEntry("11") }
    ml.removeIf { n.getBackStackEntry("12").id == it }
    ml.removeAll { n.getBackStackEntry("13").id == it }
    ml.retainAll { n.getBackStackEntry("14").id == it }
    ml.replaceAll { n.getBackStackEntry("15").id }
    ml.sortBy { n.getBackStackEntry("16").id }
    ml.sortWith { a, b -> n.getBackStackEntry("17"); 1 }
    mm.computeIfAbsent("a") { n.getBackStackEntry("18") }
    mm.compute("a") { k, v -> n.getBackStackEntry("19") }
    mm.merge("a", n.getBackStackEntry("20")) { a, b -> n.getBackStackEntry("21") }
    mm.getOrPut("a") { n.getBackStackEntry("22") }
    mm.getOrDefault("a", n.getBackStackEntry("23"))
    mm.replaceAll { a, b -> n.getBackStackEntry("24") }
    Optional.of("a").map { n.getBackStackEntry("25") }
    Optional.of("a").ifPresent { n.getBackStackEntry("26") }
    Optional.of("a").orElseGet { n.getBackStackEntry("27").id }
    list.asSequence().forEach { n.getBackStackEntry("28") }
    list.asSequence().filter { n.getBackStackEntry("29").id == "" }
    list.asSequence().map { n.getBackStackEntry("30") }.first { n.getBackStackEntry("31").id == "" }
    generateSequence { n.getBackStackEntry("32") }
    generateSequence("a") { n.getBackStackEntry("33").id }
    arr.forEach { n.getBackStackEntry("34") }
    ints.forEach { n.getBackStackEntry("35") }
    IntArray(3) { n.getBackStackEntry("36"); 1 }
    MutableList(3) { n.getBackStackEntry("37") }
    list.groupingBy { n.getBackStackEntry("38").id }
    list.chunked(2) { n.getBackStackEntry("39") }
    list.windowed(2) { n.getBackStackEntry("40") }
    list.withIndex().forEach { n.getBackStackEntry("41") }
    list.sortedWith(compareBy { n.getBackStackEntry("42").id })
    list.sortedWith(compareBy<String> { n.getBackStackEntry("43").id }.thenBy { n.getBackStackEntry("44").id })
    list.sortedWith(compareBy({ n.getBackStackEntry("45").id }, { n.getBackStackEntry("46").id }))
    maxOf(1, 2).coerceAtLeast(1).let { n.getBackStackEntry("47") }
    "a".filter { n.getBackStackEntry("48").id == "" }
    "a".trim { n.getBackStackEntry("49").id == "" }
    "a".replace(Regex("a")) { n.getBackStackEntry("50").id }
    Regex("a").replace("a") { n.getBackStackEntry("51").id }
    "a".lineSequence().map { n.getBackStackEntry("52") }
    kotlin.system.measureTimeMillis { n.getBackStackEntry("53") }
    java.io.StringReader("a").use { n.getBackStackEntry("54") }
    java.io.StringReader("a").useLines { n.getBackStackEntry("55") }
    java.io.StringReader("a").forEachLine { n.getBackStackEntry("56") }
    flow.map { n.getBackStackEntry("57") }
    flow.onEach { n.getBackStackEntry("58") }
    flow { emit(n.getBackStackEntry("59")) }
    derivedStateOf { n.getBackStackEntry("60") }
    Snapshot.withMutableSnapshot { n.getBackStackEntry("61") }
    Snapshot.observe { n.getBackStackEntry("62") }
    Snapshot.withoutReadObservation { n.getBackStackEntry("63") }
    with(LocalDensity.current) { n.getBackStackEntry("64") }
    LocalDensity.current.run { n.getBackStackEntry("65") }
    buildAnnotatedString { n.getBackStackEntry("66"); withStyle(SpanStyle()) { n.getBackStackEntry("67") } }
    SparseArrayCompat<Int>().let { n.getBackStackEntry("68") }
    mutableObjectListOf(1).forEach { n.getBackStackEntry("69") }
    mutableScatterMapOf(1 to 2).forEach { a, b -> n.getBackStackEntry("70") }
    ThreadLocal.withInitial { n.getBackStackEntry("71") }
    java.util.concurrent.Executors.newSingleThreadExecutor().execute { n.getBackStackEntry("72") }
    android.os.Handler().post { n.getBackStackEntry("73") }
    require(true) { n.getBackStackEntry("74") }
    requireNotNull(n) { n.getBackStackEntry("75") }
    check(true) { n.getBackStackEntry("76") }
    assert(true) { n.getBackStackEntry("77") }
    error(n.getBackStackEntry("78"))
    runCatching { 1 }.fold({ n.getBackStackEntry("79") }, { n.getBackStackEntry("80") })
    runCatching { 1 }.recover { n.getBackStackEntry("81") }.map { n.getBackStackEntry("82") }.getOrElse { n.getBackStackEntry("83") }
    java.util.Timer().let { t -> n.getBackStackEntry("84") }
    kotlin.concurrent.timer(period = 1) { n.getBackStackEntry("85") }
    java.util.concurrent.locks.ReentrantLock().let { l -> n.getBackStackEntry("86") }
    list.any { n.getBackStackEntry("87").id == it } && list.none { n.getBackStackEntry("88").id == it }
    list.toSortedSet { a, b -> n.getBackStackEntry("89"); 1 }
    list.binarySearch { n.getBackStackEntry("90"); 1 }
    list.onEach { n.getBackStackEntry("91") }.onEachIndexed { i, s -> n.getBackStackEntry("92") }
    buildMap { put(1, n.getBackStackEntry("93")) }
    buildSet { add(n.getBackStackEntry("94")) }
    Column { mm.putIfAbsent("a", n.getBackStackEntry("95")) }
    list.runningFold(1) { a, b -> n.getBackStackEntry("96"); 1 }
    list.scan(1) { a, b -> n.getBackStackEntry("97"); 1 }
    list.asSequence().runningFold(1) { a, b -> n.getBackStackEntry("98"); 1 }
    arr.sortWith { a, b -> n.getBackStackEntry("99"); 1 }
}

suspend fun locks(n: NavController, m: Mutex, f: @Composable () -> Unit) {
    val x: @Composable () -> Unit = { with(m) { n.getBackStackEntry("1") } }
    m.withLock { n.getBackStackEntry("2") }
}
