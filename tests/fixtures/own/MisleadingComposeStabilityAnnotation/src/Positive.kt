package fixtures.misleadingcomposestabilityannotation

import androidx.compose.runtime.Immutable

@Immutable
data class BadVar(var count: Int)

@Immutable
class BadMutableList(val items: MutableList<String>)

@Immutable
class BadStringBuilder(val buf: StringBuilder)
