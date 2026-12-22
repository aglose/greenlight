package reflectiononobjecthasnoautofix

class ReflectionOnObjectTest {
    fun testReflectOnAny(target: Any) {
        target.javaClass.getDeclaredMethod("toString").invoke(target)
    }
}
