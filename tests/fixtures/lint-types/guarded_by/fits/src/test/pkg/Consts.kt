package test.pkg

import androidx.annotation.GuardedBy
import test.pkg.Consts.L2

object Consts { const val L1 = "lock"; const val L2 = L1; private const val L3 = "lock"; val L4 = "lock"
    private val lock = Any()
    @GuardedBy(L3) private var z = 0
    fun f() { z++ }
}
class UseConsts {
    private val lock = Any()
    @GuardedBy(Consts.L1) private var a = 0
    @GuardedBy(L2) private var b = 0
    @GuardedBy("""lock""") private var c = 0
    @GuardedBy("\u006cock") private var d = 0
    @GuardedBy("${Consts.L1}") private var e = 0
    @GuardedBy(Own1) private var g = 0
    @GuardedBy(("lock")) private var h = 0
    @GuardedBy("lo" + "c" + "k") private var i = 0
    @GuardedBy("lock" ) /* */ private var j = 0
    @field:[GuardedBy("lock") Volatile] private var k = 0
    @[GuardedBy("lock") Volatile] private var l = 0
    @GuardedBy(BAD) private var m = 0
    @GuardedBy("missing$BAD") private var n = 0
    @GuardedBy("\$lock") private var o = 0
    @GuardedBy("lock\n") private var p = 0
    @GuardedBy(value = Own1) private var q = 0
    fun f() { a++; b++; c++; d++; e++; g++; h++; i++; j++; k++; l++; m++; n++; o++; p++; q++ }
    companion object { const val Own1 = "lock"; const val BAD = "bad" }
}
