package fixtures.flatprojectionfusion

class Buffer {
    val buf = mutableListOf<Int>()
    fun next(x: Int): List<Int> { buf.add(x); return buf }
}

// Non-fresh / effectful projection must not be fused.
fun reusedBuffer(xs: List<Int>, b: Buffer): List<Int> = xs.map { b.next(it) }.flatten()

// Already flatMap.
fun already(groups: List<List<String>>): List<String> = groups.flatMap { it.map(String::trim) }

// Mixed ?. and . must not be changed.
fun mixed(groups: List<List<Int>>?): List<Int>? = groups?.map { listOf(it.size) }.orEmpty().flatten()

// Identity map is another rule's job.
fun identity(groups: List<List<Int>>): List<Int> = groups.map { it }.flatten()

// Property read / identity could return an aliased buffer yielded lazily.
fun aliasedIdentity(rows: Iterable<List<Int>>): List<Int> = rows.map { row -> row }.flatten()
fun propertyRead(rows: List<Pair<Int, List<String>>>): List<String> = rows.map { it.second }.flatten()
