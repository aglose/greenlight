package test.pkg.over

import androidx.annotation.GuardedBy

interface F { @get:GuardedBy("this") val it2: F }
abstract class H : F
open class DD : Thread()
@GuardedBy("this") var key: DD? = null
val String.key: Int get() = 0
@GuardedBy("this") var top: DD? = null
@GuardedBy("this") var any: Any? = null
class Host {
    @Synchronized fun g1() { key = null; object : H() { fun q() { it2 } } }
    @Synchronized fun g2() { top = null; object : H() { fun q() { it2 } } }
    @Synchronized fun g3() { any = null; object : H() { fun q() { it2 } } }
    @Synchronized fun g4() { key; object : H() { fun q() { it2 } } }
    @Synchronized fun g5() { top; object : H() { fun q() { it2 } } }
    @Synchronized fun g6() { any; object : H() { fun q() { it2 } } }
    fun g7() { any = null; object : H() { fun q() { it2 } } }
    fun H.g8() { any = null; object : H() { fun q() { it2 } } }
    fun H.g9() { key = null; object : H() { fun q() { it2 } } }
}
open class Sup { companion object { val shade = 1; fun shaded() {} ; @GuardedBy("Sup.class") var own = 0; @GuardedBy("Sup.class") fun owned() {} } }
@GuardedBy("InheritedKt.class") val shade = 2
@GuardedBy("InheritedKt.class") fun shaded() {}
class Under : Sup() { fun a() { shade; shaded(); own; owned() }; inner class I { fun a() { shade; shaded(); own; owned() } }; class N { fun a() { shade; shaded(); own; owned() } } }
class Around { @GuardedBy("this") var shade = 1; @GuardedBy("this") fun shaded() {}; inner class In : Sup() { fun a() { shade; shaded(); own; owned() } } ; fun a() { shade; shaded(); object : Sup() { fun q() { shade; shaded(); own; owned() } } } }
