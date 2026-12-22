package classfornamewithcastpreservestargetclass

interface TargetInterface

class CastReflectionTest {
    fun testCastTarget(): TargetInterface? {
        val clazz = Class.forName("com.example.TargetImpl") as Class<TargetInterface>
        return clazz.getDeclaredConstructor().newInstance()
    }
}
