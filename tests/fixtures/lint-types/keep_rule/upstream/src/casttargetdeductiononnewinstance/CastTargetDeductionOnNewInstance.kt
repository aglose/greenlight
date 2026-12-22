package casttargetdeductiononnewinstance

interface InputMerger

class InputMergerFactory {
    fun fromClassName(className: String): InputMerger? {
        val clazz = Class.forName(className)
        return clazz.getDeclaredConstructor().newInstance() as InputMerger
    }

    fun fromClassNameDelayed(className: String): InputMerger {
        val clazz = Class.forName(className)
        val instance = clazz.getDeclaredConstructor().newInstance()
        return instance as InputMerger
    }
}
