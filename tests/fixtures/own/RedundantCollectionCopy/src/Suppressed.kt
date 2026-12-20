package fixtures.redundantcollectioncopy

@Suppress("RedundantCollectionCopy")
fun suppressed(xs: Iterable<String>): Set<String> = xs.toList().toSet()
