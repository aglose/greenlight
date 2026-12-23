package a.b

/** See [the docs](https://example.com/a_(b)) for [String] and [a link][String]. */
class One

/**
 * [text](url) at the start, then [two](x)[links](y) and `[code](z)`.
 *     [an indented](block)
 * A [link over
 * two lines](https://example.com
 *   "title") and [empty]() and [](nothing).
 * Not links: [open](https://example.com, \[escaped](x), [a [nested](b) one.
 *
 * @see [the site](https://example.com) the subject is `[the`
 * @param T [T](t) and [T]
 * @return [a.b] x](y) z](w) [T]
 */
class Two<T> {
    /**	    [after tabs](x)    [after spaces](y)	*/
    val a = 1

    /** [last](x)*/
    fun f() = a // [not](a doc)
}

/** ```
 * [in a fence](x)
 * ```
 * [after it](x) */
fun g() = Unit
