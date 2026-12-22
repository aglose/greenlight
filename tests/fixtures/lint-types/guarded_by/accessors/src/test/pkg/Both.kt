package both

import androidx.annotation.GuardedBy

@JvmInline value class Meters(val value: Int)

class Both {
    @GuardedBy("this") @get:GuardedBy("itself") var field: () -> Int = { 1 }
        set(q) { field = q }

    fun use() {
        this.field()
        this::field
    }
}

fun use(both: Both) {
    both.field
    both.field = { 2 }
}

class Lengths {
    @set:JvmName("putLength") @get:GuardedBy("missing") var length: Meters?
        get() = null
        set(value) {}
    @get:GuardedBy("missing") var width: Meters?
        get() = null
        set(value) {}
    @set:JvmName("putDepth") @get:GuardedBy("missing") var depth: Int?
        get() = null
        set(value) {}
}
