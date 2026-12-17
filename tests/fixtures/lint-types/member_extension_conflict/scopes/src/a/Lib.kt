package a
interface L { fun m(); fun n(x: String); val p: Int; fun d(x: Int = 1) }
open class Open { fun o() {} }
class Sub : Open()
class G<T> { fun g(x: T) {} }
