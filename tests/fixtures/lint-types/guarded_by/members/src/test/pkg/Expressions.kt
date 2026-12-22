package test.pkg

import androidx.annotation.GuardedBy

class Node {
    val lock = Any()

    @JvmField @GuardedBy("lock") var next: Node? = null

    @GuardedBy("lock") private var self: Node = this

    @GuardedBy("lock") private var list = mutableListOf<Int>()

    @GuardedBy("lock") private var array = IntArray(3)

    @GuardedBy("lock") private var callback: () -> Unit = {}

    @GuardedBy("lock") private var flag = false

    @GuardedBy("lock") private var text: String? = null

    @GuardedBy("lock") private var pair = 1 to 2

    @GuardedBy("lock") private fun guarded(): Node = this

    fun plain(): Node = this

    fun positions(other: Node, maybe: Node?) {
        self.next = null
        self.next?.next
        self.self.self
        other.self = this
        other.next
        maybe?.self
        maybe?.next = null
        maybe!!.self
        (other).self
        other.plain().self
        other.guarded().self
        maybe?.guarded()?.self
        guarded().guarded()
        this.self.guarded()
        other
            .guarded()
            .self
    }

    fun expressions(): Int {
        list[0] = 1
        list[0]
        list += 2
        array[1]++
        array[1] += 2
        callback()
        callback.invoke()
        if (flag) return 1
        while (!flag) break
        when (flag) {
            true -> 1
            else -> 2
        }
        when (val f = flag) {
            true -> 1
            else -> 2
        }
        for (i in list) println(i)
        println("$text and ${text?.length} and $this")
        text?.length ?: return 2
        text!!.length
        val (a, b) = pair
        text is String
        3 in list
        text as String
        named(text = text)
        val local = object {
            val inner = flag
            val getter get() = flag
        }
        return if (flag) 1 else 2
    }

    fun named(text: String?) {}

    fun expressionBody() = flag

    fun defaultValue(x: Boolean = flag) {}

    fun localFunction() {
        fun local() = flag
        local()
    }

    fun localClass() {
        class Local {
            val x = flag
            init { println(flag) }
            fun f() = flag
        }
    }

    val getterBody: Boolean get() = flag

    var accessors: Boolean
        get() = flag
        set(value) {
            flag = value
        }

    val lambdaValue = { flag }

    val lazyValue by lazy { flag }

    fun references() {
        val a = this::next
        val b = Node::next
        val c = ::flag
        val d = this::guarded
        val e = Node::guarded
        val g = ::guarded
        val h = list::size
        val i = self::plain
        val j = this.self::plain
    }

    companion object {
        fun access(node: Node) {
            node.flag = true
            node.guarded()
        }
    }
}

fun outside(node: Node) {
    node.next
    println(node.next?.next)
}

val topLevel = Node().next
val topLevelGetter get() = Node().next
