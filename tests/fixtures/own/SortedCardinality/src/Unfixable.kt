package fixtures.sortedcardinality

// `sortedBy` selector may have side effects: reported without a safe edit.
fun countBy(names: List<String>): Int = names.sortedBy { it.length }.count()
