package case01

@Deprecated("deprecation message")
abstract class Foo {
    abstract fun bar() : Int

    fun baz() {
    }
}

abstract class Oof : Foo() {
    fun spam() {
    }
}
