package lowlevelandkclassreceivernotleakedorsilenced

import kotlin.reflect.KClass

class LowLevelReceivers {
    fun onKClass(c: Class<KClass<*>>) {
        c.getDeclaredMethod("foo")
    }

    fun onUnit(c: Class<Unit>) {
        c.getDeclaredMethod("foo")
    }

    fun onNothing(c: Class<Nothing>) {
        c.getDeclaredMethod("foo")
    }

    fun onAny(c: Class<Any>) {
        c.getDeclaredMethod("foo")
    }

    fun onList(c: Class<List<*>>) {
        c.getDeclaredMethod("foo")
    }
}
