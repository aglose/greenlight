package fixtures.enumvaluesallocation

enum class Tag { X, Y }

@Suppress("EnumValuesAllocation")
fun suppressed(): Int = Tag.values().size
