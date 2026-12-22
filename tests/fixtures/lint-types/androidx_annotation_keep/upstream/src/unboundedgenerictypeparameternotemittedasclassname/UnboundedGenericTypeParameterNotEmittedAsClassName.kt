package unboundedgenerictypeparameternotemittedasclassname

class DatabaseLoader {
    fun <T, C> findAndInstantiateDatabaseImpl(
        klass: Class<C>,
        suffix: String = "_Impl",
    ): T {
        val fullPackage: String = klass.`package`?.name ?: ""
        val name: String = klass.canonicalName!!
        val postPackageName =
            if (fullPackage.isEmpty()) name else name.substring(fullPackage.length + 1)
        val implName = postPackageName.replace('.', '_') + suffix
        val fullClassName =
            if (fullPackage.isEmpty()) implName else "$fullPackage.$implName"
        @Suppress("UNCHECKED_CAST")
        val aClass = Class.forName(fullClassName, true, klass.classLoader) as Class<T>
        return aClass.getDeclaredConstructor().newInstance()
    }

    @Suppress("UNCHECKED_CAST")
    fun <T> loadUnboundedClass(name: String): Class<T> {
        return Class.forName(name) as Class<T>
    }
}
