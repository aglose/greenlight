package other

import androidx.annotation.GuardedBy
class Thing { fun h() = 1; @GuardedBy("this") fun m() = 1; fun shared() = 1 }
class Multi
fun imported() = 2
@GuardedBy("OtherKt.class") fun star() = 1
@GuardedBy("OtherKt.class") val starVal: Int get() = 1
fun pub() = 3
