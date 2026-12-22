package genericclassconstantinannotation

import androidx.annotation.keep.UsesReflectionToConstruct

interface EntryProvider<K>

class DynamicEntryLoader<T : Any> {
    @Suppress("UNCHECKED_CAST")
    @UsesReflectionToConstruct(
        classConstant = EntryProvider::class,
        parameterTypes = [],
    )
    fun initializeAnnotated(className: String): EntryProvider<T> {
        return Class.forName(className).getConstructor().newInstance()
            as EntryProvider<T>
    }

    @Suppress("UNCHECKED_CAST")
    fun initializeUnannotated(className: String): EntryProvider<T> {
        return Class.forName(className).getConstructor().newInstance()
            as EntryProvider<T>
    }
}
