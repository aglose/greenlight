package test.data

import android.os.Build
import androidx.annotation.ChecksSdkIntAtLeast
import androidx.annotation.RequiresApi
import androidx.wear.protolayout.expression.RequiresSchemaVersion

/** Schema helpers of an app. */
object SchemaVersions {
    const val V200 = 200
    @get:ChecksSdkIntAtLeast(api = 33) val supports200: Boolean get() = Build.VERSION.SDK_INT >= 33
    @JvmStatic @ChecksSdkIntAtLeast(api = Build.VERSION_CODES.TIRAMISU) fun supports() = Build.VERSION.SDK_INT >= 33
    @ChecksSdkIntAtLeast(api = 33, lambda = 0) inline fun <T> on200(f: () -> T): T? = if (supports()) f() else null
    @ChecksSdkIntAtLeast(parameter = 0) fun supports(n: Int) = Build.VERSION.SDK_INT >= n
    @ChecksSdkIntAtLeast(parameter = 0, lambda = 1) inline fun on(n: Int, f: () -> Unit) { if (supports(n)) f() }
}

interface Repo<T> {
    @RequiresSchemaVersion(major = 1, minor = 200) suspend fun load(id: String): T
    @RequiresSchemaVersion(major = 1, minor = 200) fun save(t: T)
    @RequiresSchemaVersion(major = 1, minor = 200) fun all(): List<T>
}

abstract class BaseRepo<K, V> : Repo<V> { @RequiresSchemaVersion(major = 1, minor = 200) protected open fun key(v: V): K = TODO(); override fun all(): List<V> = emptyList() }

data class Item(val id: String, val n: Int = 0)

class ItemRepo : BaseRepo<String, Item>() {
    override suspend fun load(id: String) = Item(id)
    override fun save(t: Item) { key(t) }
    override fun key(v: Item): String = v.id
    fun sync(l: List<Item>) = l.forEach { save(it) }
}

class ItemsRepo : BaseRepo<String, List<Item>>() {
    override suspend fun load(id: String) = listOf(Item(id))
    override fun save(t: List<Item>) { println(key(t)) }
    override fun key(v: List<Item>): String = v.first().id
    fun sync(l: List<Item>) { save(l); all() }
}

@RequiresApi(33)
class NewRepo(private val r: Repo<Item>) : Repo<Item> by r { fun a() = all(); suspend fun b() = load("") }

class Wrap(private val r: Repo<Item>, private val s: ItemsRepo) {
    suspend fun a() = r.load("a").copy(n = 1)
    suspend fun b() = s.load("a").firstOrNull()?.id
    fun c() { r.save(Item("")); s.save(listOf()); s.sync(listOf()); r.all().size; s.all().flatten().map { r.save(it) } }
    fun d() {
        if (SchemaVersions.supports200) c1()
        if (SchemaVersions.supports()) r.all()
        if (SchemaVersions.supports(33)) r.all()
        if (SchemaVersions.supports(30)) r.all()
        SchemaVersions.on200 { r.all() }
        SchemaVersions.on(33) { r.all() }
        SchemaVersions.on(30) { r.all() }
        with(SchemaVersions) { if (supports200) r.all(); if (supports()) r.all(); on200 { r.all() } }
        SchemaVersions.apply { r.all() }
        if (!SchemaVersions.supports()) return
        r.all()
    }
    private fun c1() = Unit
}
