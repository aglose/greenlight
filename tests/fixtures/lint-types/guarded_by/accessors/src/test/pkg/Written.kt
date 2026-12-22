package written

import androidx.annotation.GuardedBy

open class Written {
    @set:GuardedBy("this") @get:JvmName("url1") var URL: Any = 1
        set(value) { field = value }
    @set:GuardedBy("this") @get:JvmName("url2") var url: Any = 1
        set(value) { field = value }
    @set:GuardedBy("this") @get:JvmName("url3") var Url: Any = 1
    @get:GuardedBy("this") @set:JvmName("url4") var UrL: Any = 1
    @get:GuardedBy("this") @set:JvmName("url5") var uRL: Any = 1
        get() = field
    @set:GuardedBy("this") var plain: Any = 1

    fun write() {
        URL = 1
        url = 1
        Url = 1
        uRL = 1
        plain = 1
    }

    fun read() {
        URL
        url
        Url
        UrL
        uRL
        plain
    }
}
