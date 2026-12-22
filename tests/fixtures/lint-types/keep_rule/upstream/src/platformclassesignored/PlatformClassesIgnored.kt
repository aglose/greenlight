package platformclassesignored

import android.graphics.drawable.Icon

class PlatformReflectionTest {
    fun accessPlatformHiddenApis(icon: Icon) {
        Class.forName("android.view.GhostView")
        Class.forName("android.os.SystemProperties")
        Class.forName("libcore.icu.ICU")
        Class.forName("com.android.internal.view.menu.MenuBuilder")
        icon.javaClass.getDeclaredMethod("getBitmap")
    }
}
