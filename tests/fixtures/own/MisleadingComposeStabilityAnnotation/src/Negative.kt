package fixtures.misleadingcomposestabilityannotation

import androidx.compose.runtime.Immutable
import androidx.compose.runtime.Stable

@Immutable
data class GoodImmutable(val count: Int, val tags: List<String>)

// Idiomatic @Immutable wrapper over packed primitive arrays (Kotlin has no immutable FloatArray/ByteArray).
@Immutable
class GoodPackedArray(val bytes: ByteArray, val series: FloatArray)

@Stable
class GoodStable(var count: Int)

@Immutable
class ComputedOnly(val raw: String) {
    val parts: MutableList<String> get() = mutableListOf(raw)
}

// Private internal memoization cache does not violate @Immutable's public-property contract.
@Immutable
class PrivateCache(val x: Int) {
    private var cache = 0
    fun doubled(): Int { cache = x * 2; return cache }
}
