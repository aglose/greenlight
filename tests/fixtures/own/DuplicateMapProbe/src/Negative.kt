package fixtures.duplicatemapprobe

import java.util.concurrent.ConcurrentHashMap

// Nullable values: present-with-null != absent.
fun nullable(m: Map<String, Int?>, k: String): Int? = if (m.containsKey(k)) m[k] else -1

// Different keys.
fun twoKeys(m: Map<String, Int>, a: String, b: String): Int? = if (m.containsKey(a)) m[b] else null

// Side-effecting call between probe and read.
fun touch(m: MutableMap<String, Int>) { m.clear() }
fun between(m: MutableMap<String, Int>, k: String): Int? {
    if (m.containsKey(k)) {
        touch(m)
        return m[k]
    }
    return null
}

// Probe then write.
fun ensure(m: MutableMap<String, Int>, k: String) {
    if (!m.containsKey(k)) m[k] = 1
}

// Concurrent map excluded.
fun concurrent(m: ConcurrentHashMap<String, Int>, k: String): Int = if (m.containsKey(k)) m.getValue(k) else 0
