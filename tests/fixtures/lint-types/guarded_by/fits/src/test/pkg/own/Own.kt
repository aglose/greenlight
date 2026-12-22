package test.pkg.own

annotation class GuardedBy(val lock: String)
@Target(AnnotationTarget.FIELD, AnnotationTarget.FUNCTION, AnnotationTarget.PROPERTY_GETTER, AnnotationTarget.PROPERTY_SETTER)
annotation class OnField(val value: String)

class Own {
    private val lock = Any()
    @GuardedBy("lock") private var a = 0
    @field:GuardedBy("lock") private var b = 0
    @GuardedBy(lock = "lock") fun c() {}
    @GuardedBy("lock") fun d() {}
    @GuardedBy("missing") fun e() {}
    @get:GuardedBy("lock") val f = 0
    fun use() { a++; b++; c(); d(); e(); println(f) }
}
