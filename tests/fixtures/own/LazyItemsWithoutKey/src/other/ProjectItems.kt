package fixture.lazykey.other

// The project's own `items`: not androidx's.
fun <T> items(list: List<T>, content: (T) -> Unit) = list.forEach(content)

fun use() {
    items(listOf(1)) { var x = it; x++ }
}
