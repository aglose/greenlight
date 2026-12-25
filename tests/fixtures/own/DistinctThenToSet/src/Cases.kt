package p

fun uniqueIds(ids: List<String>): Set<String> = ids.distinct().toSet()

fun uniqueNullable(ids: List<String>?): Set<String>? = ids?.distinct()?.toSet()

fun alreadyGood(ids: List<String>): Set<String> = ids.toSet()
