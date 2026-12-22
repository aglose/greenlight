package test.pkg

import androidx.annotation.GuardedBy

open class In2
class Fin2
interface Out2<out T>
interface InV<in T>
class Inf<K>(private val lock: Any) {
    @GuardedBy("lock") var a: Set<out In2> = TODO()
    @GuardedBy("lock") var b: Set<out Fin2> = TODO()
    @GuardedBy("lock") var c: MutableSet<out In2> = TODO()
    @GuardedBy("lock") var d: MutableSet<out Fin2> = TODO()
    @GuardedBy("lock") var e: Out2<out In2> = TODO()
    @GuardedBy("lock") var f: InV<in In2> = TODO()
    @GuardedBy("lock") var g: InV<In2> = TODO()
    @GuardedBy("lock") var h: InV<Fin2> = TODO()
    @GuardedBy("lock") var i: InV<Any> = TODO()
    @GuardedBy("lock") var j: InV<in Any> = TODO()
    @GuardedBy("lock") var k: Out2<K> = TODO()
    @GuardedBy("lock") var l: InV<K> = TODO()
    @GuardedBy("lock") var m = java.util.Collections.synchronizedList(ArrayList<CharSequence>())
    @GuardedBy("lock") var n = java.util.Collections.synchronizedList(ArrayList<String>())
    @GuardedBy("lock") var o = java.util.Collections.synchronizedSet(HashSet<In2>())
    @GuardedBy("lock") var p = java.util.Collections.newSetFromMap(java.util.WeakHashMap<In2, Boolean>())
    @GuardedBy("lock") var q = java.util.Collections.emptyMap<String, In2>()
    @GuardedBy("lock") var r = java.util.concurrent.ConcurrentHashMap<String, In2>().values
    @GuardedBy("lock") var s = java.util.concurrent.ConcurrentHashMap<String, In2>()
    @GuardedBy("lock") var t = java.util.concurrent.CompletableFuture<In2>()
    @GuardedBy("lock") var u = java.util.concurrent.Executors.callable { }
    @GuardedBy("lock") var v = Thread.getAllStackTraces()
    @GuardedBy("lock") var w = System.getenv()
    @GuardedBy("lock") var x = java.util.Arrays.asList("a", "b")
    @GuardedBy("lock") var y = ArrayDeque<In2>()
    @GuardedBy("lock") var z = java.util.ArrayDeque<In2>().iterator()
    @GuardedBy("lock") var aa = arrayOf(In2())
    @GuardedBy("lock") var ab = java.util.concurrent.CopyOnWriteArraySet<In2>()
    @GuardedBy("lock") var ac = java.util.TreeMap<String, In2>().headMap("a")
    @GuardedBy("lock") var ad = java.util.stream.Stream.of("a")
    @GuardedBy("lock") var ae = String::class.java.getAnnotations()
    @GuardedBy("lock") var af = "a".split(",").toTypedArray()
    @GuardedBy("lock") var ag = LinkedHashMap<String, Set<In2>>()
    @GuardedBy("lock") var ah = java.util.concurrent.atomic.AtomicReference<List<In2>>()
    @GuardedBy("lock") var ai: Map<out In2, In2> = TODO()
    @GuardedBy("lock") var aj: List<E2> = TODO()
    @GuardedBy("lock") var ak: List<Nothing> = TODO()
    @GuardedBy("lock") var al: List<Any> = TODO()
    @GuardedBy("lock") var am = android.os.Bundle().keySet()
    @GuardedBy("lock") var an = java.io.File("a").listFiles()
    @GuardedBy("lock") var ao = android.content.Intent().getStringArrayListExtra("a")
}
enum class E2 { A { override fun toString() = "" }, B }
