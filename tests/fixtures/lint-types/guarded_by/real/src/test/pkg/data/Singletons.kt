package test.pkg.data

import android.content.Context
import androidx.annotation.GuardedBy
import androidx.annotation.VisibleForTesting
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

class Database private constructor(private val context: Context) {
    companion object {
        private val LOCK = Any()

        @GuardedBy("LOCK")
        @Volatile
        private var INSTANCE: Database? = null

        fun get(context: Context): Database =
            INSTANCE ?: synchronized(LOCK) {
                INSTANCE ?: Database(context.applicationContext).also { INSTANCE = it }
            }

        fun getChecked(context: Context): Database {
            INSTANCE?.let { return it }
            synchronized(LOCK) {
                val current = INSTANCE
                if (current != null) return current
                val made = Database(context)
                INSTANCE = made
                return made
            }
        }

        @JvmStatic
        @VisibleForTesting
        fun reset() {
            INSTANCE = null
        }

        @JvmStatic
        @Synchronized
        fun resetSynchronized() {
            INSTANCE = null
        }
    }

    fun other() = INSTANCE
    fun otherHeld() = synchronized(LOCK) { INSTANCE }
}

class PerThis {
    companion object {
        @GuardedBy("this")
        private var instance: PerThis? = null

        @GuardedBy("PerThis::class") private var byClassLiteral = 0
        @GuardedBy("PerThis.class") private var byClass = 0

        fun get() = instance ?: synchronized(this) { instance ?: PerThis().also { instance = it } }
        fun byClass() = synchronized(PerThis::class.java) { byClass++ }
        fun byKClass() = synchronized(PerThis::class) { byClass++ }
        fun byThis() = synchronized(this) { byClass++ }
        fun byLiteral() { byClassLiteral++ }
    }
}

object Registry {
    private val lock = Any()
    @GuardedBy("lock") private val listeners = mutableListOf<() -> Unit>()
    @GuardedBy("this") private var version = 0
    @GuardedBy("Registry") private var byName = 0
    @GuardedBy("lock") var public = 0
        private set
    @GuardedBy("lock") @VisibleForTesting internal var visible = 0

    fun register(l: () -> Unit): () -> Unit {
        synchronized(lock) { listeners += l }
        return { synchronized(lock) { listeners -= l } }
    }

    fun unregister(l: () -> Unit) {
        listeners -= l
        listeners.remove(l)
    }

    fun fire() {
        val copy = synchronized(lock) { listeners.toList() }
        copy.forEach { it() }
        listeners.forEach { it() }
    }

    @Synchronized fun bump() { version++; public++ }
    fun bumpNamed() = synchronized(Registry) { version++; byName++ }
    fun bumpThis() = synchronized(this) { version++ }
    fun bumpNothing() { version++; public++; visible++ }
}

fun registryFromOutside() {
    println(Registry.public)
    Registry.visible++
}

class Repo(private val scope: CoroutineScope) {
    private val mutex = Mutex()
    private val lock = Any()

    @GuardedBy("mutex") private var byMutex = 0
    @GuardedBy("lock") private var jobs = 0
    @GuardedBy("lock") private val state = MutableStateFlow(0)
    @GuardedBy("lock") lateinit var late: String

    init {
        jobs = 1
        scope.launch { jobs++ }
    }

    val lazily by lazy { jobs }
    val initialized = jobs
    val provider: () -> Int = { jobs }
    val listener = object : Runnable {
        override fun run() {
            jobs++
            synchronized(lock) { jobs++ }
        }
    }

    suspend fun refresh() {
        mutex.withLock { byMutex++; jobs++ }
        byMutex++
    }

    fun start() {
        scope.launch {
            jobs++
            synchronized(lock) { jobs++ }
        }
        synchronized(lock) {
            scope.launch { jobs++ }
            state.value = 1
            state.update { it + jobs }
        }
        state.value = 2
        state.update { it + 1 }
        println(late)
        if (::late.isInitialized) late = ""
    }

    fun local() {
        fun helper() { jobs++ }
        helper()
        synchronized(lock) { helper() }
        val f = fun() { jobs++ }
        f()
    }

    fun withDefaults(a: Int = jobs, b: () -> Int = { jobs }) = a + b()

    fun conditions(a: Boolean) {
        if (a && jobs > 0) return
        while (jobs > 0) { synchronized(lock) { jobs-- } }
        val x = if (a) jobs else synchronized(lock) { jobs }
        val y = try { jobs } catch (e: Exception) { jobs } finally { jobs }
        val z = arrayOf(jobs, x, y).also { a -> println(a[jobs]) }
        listOf(1).map { it + jobs }.filter { it > jobs }.sumOf { jobs }
        sequenceOf(1).map { it + jobs }
        buildList { add(jobs) }
        buildString { append(jobs) }
        repeat(jobs) { jobs++ }
        println(z)
    }

    private inner class Worker {
        @GuardedBy("lock") private var mine = 0
        @GuardedBy("this") private var own = 0

        fun work() {
            jobs++
            mine++
            synchronized(lock) { jobs++; mine++; own++ }
            synchronized(this) { own++ }
            synchronized(this@Repo) { own++ }
            synchronized(this@Repo.lock) { jobs++; mine++; this@Repo.jobs++ }
        }
    }

    class Holder(private val repo: Repo) {
        fun hold() {
            repo.jobs++
            synchronized(repo.lock) { repo.jobs++ }
            repo.apply { jobs++; synchronized(lock) { jobs++ } }
            with(repo) { synchronized(lock) { jobs++ } }
            repo.run { synchronized(repo.lock) { jobs++ } }
            synchronized(repo.lock) { repo.apply { jobs++ } }
        }
    }
}
