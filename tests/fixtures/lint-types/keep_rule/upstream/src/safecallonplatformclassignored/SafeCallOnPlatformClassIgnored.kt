package safecallonplatformclassignored

class SafeCallPlatformTest {
    private var systemPropertiesClass: Class<*>? = null

    fun testSafeCall(): Boolean {
        if (systemPropertiesClass == null) {
            systemPropertiesClass = Class.forName("android.os.SystemProperties")
        }
        val method = systemPropertiesClass?.getDeclaredMethod(
            "getBoolean",
            String::class.java,
            Boolean::class.java,
        )
        return method != null
    }
}
