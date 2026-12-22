package declaredfieldswildcardquickfix

class WildcardFieldTest {
    fun inspectFields(target: TargetClass) {
        val fields = target.javaClass.declaredFields
    }
}

class TargetClass {
    val id: Int = 0
    val name: String = ""
}
