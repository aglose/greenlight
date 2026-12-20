package fixtures.redundantcollectioncopy

// toSet().toList() deduplicates — NOT redundant!
fun dedup(xs: List<String>): List<String> = xs.toSet().toList()

// Map.toList() turns Map into List<Pair<K, V>> — NOT redundant before toSet()!
fun mapEntries(m: Map<String, Int>): Set<Pair<String, Int>> = m.toList().toSet()

// Single conversion.
fun single(xs: Iterable<String>): Set<String> = xs.toSet()

// Sequence materialization before toSet() changes evaluation order.
fun seqToSet(xs: Sequence<String>): Set<String> = xs.toList().toSet()
