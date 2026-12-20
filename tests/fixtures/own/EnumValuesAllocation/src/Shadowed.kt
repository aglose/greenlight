package fixtures.enumvaluesallocation.shadowed

// Custom Array<G> extension in this package must not be hijacked by EnumEntries<G>.
enum class CustomExtEnum { A, B }
fun Array<CustomExtEnum>.map(f: (CustomExtEnum) -> String): String = "custom"
fun customExtMap(): String = CustomExtEnum.values().map { it.name }
fun Array<CustomExtEnum>.indexOf(a: String): Int = 99
fun customExtIndexOf(): Int = CustomExtEnum.values().indexOf("abc")
