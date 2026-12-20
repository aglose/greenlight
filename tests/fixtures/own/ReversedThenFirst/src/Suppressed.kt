package fixtures.reversedthenfirst.suppressed

@Suppress("ReversedThenFirst")
fun byId(xs: List<String>): String? = xs.reversed().firstOrNull()

@Suppress("greenlight:ReversedThenFirst")
fun byPrefixedId(xs: List<String>): String? = xs.reversed().firstOrNull()

@Suppress("collections")
fun bySet(xs: List<String>): String? = xs.reversed().firstOrNull()

@Suppress("collections:ReversedThenFirst")
fun bySetAndId(xs: List<String>): String? = xs.reversed().firstOrNull()

@Suppress("all")
fun byAll(xs: List<String>): String? = xs.reversed().firstOrNull()

// Not names of this rule: reported.
@Suppress("detekt:ReversedThenFirst", "algorithms", "reversedthenfirst")
fun notSuppressed(xs: List<String>): String? = xs.reversed().firstOrNull()
