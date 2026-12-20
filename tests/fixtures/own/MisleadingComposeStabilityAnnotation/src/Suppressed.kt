package fixtures.misleadingcomposestabilityannotation

import androidx.compose.runtime.Immutable

@Suppress("MisleadingComposeStabilityAnnotation")
@Immutable
data class Suppressed(var count: Int)
