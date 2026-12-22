package test.pkg

import androidx.annotation.GuardedBy

class Chains(@GuardedBy("lock") val ctor: Chains) {
    val lock = Any()
    val plain = this
    @GuardedBy("lock") @JvmField val self = this
    @get:GuardedBy("lock") val getter get() = this
    @GuardedBy("lock") fun next() = this
    fun other() = this
    val list = listOf(this)

    fun chains() {
        self.plain
        self.plain.plain
        self.plain.plain.plain
        self.other()
        self.other().plain
        self.other().other()
        self.plain.other()
        plain.self.plain
        plain.self.other()
        plain.self.other().other()
        other().self
        other().self.plain
        next().plain
        next().plain.plain
        next().next()
        next().other()
        plain.next().plain
        plain.next().other().plain
        self?.plain?.plain
        (self).plain
        (self).plain.plain
        self!!.plain
        self!!.plain.plain
        (self.plain).plain
        self.list[0].plain
        list[0].self.plain
        self.list.map { it.self.plain }
        self.plain.let { self.plain }
        this.self.plain
        this.self.plain.plain
        this.plain.self
        getter.plain.plain
        ctor.plain.plain
        this.ctor.plain.plain
        plain.ctor.plain.plain
        println(self.plain.plain)
        println("${self.plain.plain} $self")
        self.plain.plain = self.plain
        self.list.size + self.list.size
        this@Chains.self.plain
        test.pkg.TopObject.guarded
        test.pkg.TopObject.other.guarded
        TopObject.guarded.length
        self::plain
        self.plain::plain
        self.plain::class
        self.plain == self.plain.plain
        self.plain as Chains
        self.plain is Chains
        if (self.plain.plain == null) return
        when (self.plain.plain) { self.plain -> 1 }
        for (x in self.list) println(x)
        for (x in self.plain.list) println(x)
        val (a, b) = self.plain.list
        throw IllegalStateException("$self ${self.other()}")
    }

    fun held() {
        synchronized(lock) {
            self.plain.self
            plain.self.self
            next().next()
            this.plain.self
        }
        synchronized(plain.lock) {
            plain.self.plain
            this.plain.self
        }
        synchronized(this.plain.plain.lock) {
            plain.self
            this.plain.other().self
        }
        synchronized(this.plain) { }
    }
}

object TopObject {
    val lock = Any()
    @GuardedBy("lock") @JvmField val guarded = ""
    @JvmField val other = this
}
