package fixtures.mapkeyiterationlookup

import java.util.EnumMap
import java.util.concurrent.ConcurrentHashMap

enum class Day { MON, TUE }

// Body writes the map.
fun bump(m: MutableMap<String, Int>) {
    for (k in m.keys) {
        m[k] = (m[k] ?: 0) + 1
        println(m[k])
    }
}

// Different map.
fun other(a: Map<String, Int>, b: Map<String, Int>) {
    for (k in a.keys) println(b[k])
}

// Call before lookup may mutate map.
fun refresh(m: MutableMap<String, Int>) { m.clear() }
fun callFirst(m: MutableMap<String, Int>) {
    for (k in m.keys) {
        refresh(m)
        println(m[k])
    }
}

// Excluded map types.
fun enumMap(m: EnumMap<Day, Int>) {
    for (k in m.keys) println(m[k])
}
fun concMap(m: ConcurrentHashMap<String, Int>) {
    for (k in m.keys) println(m[k])
}

// Already entries.
fun entries(m: Map<String, Int>) {
    for ((k, v) in m) println("$k=$v")
}

// Delegated local read executes mutation before lookup.
fun lazyMutate(m: MutableMap<String, Int>) {
    val write by lazy { m["a"] = 100 }
    for (k in m.keys) { write; println(m[k]) }
}
