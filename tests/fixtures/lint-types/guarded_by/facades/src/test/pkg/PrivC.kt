package test.pkg

import other.*
import other.star as pub
import other.starVal as shared
fun useC() { state; helper(); helper2(1); "".ext; "".extf(); shared; pub(); imported(); star(); PC().m() }
fun useC2(t: Thing) { t.run { imported(); star(); h(); shared() } }
