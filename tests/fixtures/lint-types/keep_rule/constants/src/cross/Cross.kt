package cross

import consts.*
import consts.O.V

class Cross {
    fun b01() { Class.forName(PRE + "B01") }
    fun b02() { Class.forName(NOTCONST) }
    fun b03() { Class.forName(DERIVED) }
    fun b04() { Class.forName(DERIVED2) }
    fun b05() { Class.forName(JF) }
    fun b06() { Class.forName(O.C) }
    fun b07() { Class.forName(O.V) }
    fun b08() { Class.forName(O.J) }
    fun b09() { Class.forName(O.S) }
    fun b10() { Class.forName(En.A.cls) }
    fun b11(k: K) { Class.forName(k.ctor) }
    fun b12(k: K) { Class.forName(k.assigned) }
    fun b13() { Class.forName(K.CP) }
    fun b14() { Class.forName(if (DEBUG) "a.b.B14" else "a.b.B14b") }
    fun b15() { Class.forName(V) }
    fun b16() { if (DEBUG) Class.forName(NOTCONST) }
    fun b17() { val x = DEBUG; Class.forName(if (x) "a.b.B17" else "a.b.B17b") }
    fun b18() { Class.forName("a.b.B18_" + N) }
}
