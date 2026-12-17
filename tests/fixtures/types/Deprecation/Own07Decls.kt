package d7

const val SUP = "DEPRECATION"
const val OTHER = "UNCHECKED_CAST"
typealias Sup = Suppress
annotation class Ann(val s: String)

@Deprecated("c7") fun c7() {}
@Deprecated("c7 cls") class C7
@Deprecated("gen") class G7<T>
