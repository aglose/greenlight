package test

actual fun Service(name: String): Service = object : Service {
    override fun update(n: Int) = n
}

actual class Expected actual constructor(n: Int) {
    actual fun f(n: Int): Int = n
}
