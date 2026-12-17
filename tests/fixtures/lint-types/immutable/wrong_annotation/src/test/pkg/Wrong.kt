package test.pkg

import androidx.compose.runtime.Immutable as ComposeImm
import other.Immutable

@Immutable class SameName(var a: Int, val l: List<Int>)
@ComposeImm class Compose(var a: Int, val l: List<Int>)
@javax.annotation.concurrent.Immutable class Javax(var a: Int, val l: List<Int>)
@Immutable interface SameNameI
class ImplSameName : SameNameI
@ComposeImm interface ComposeI
class ImplCompose : ComposeI { var x = 1 }
@Immutable open class SameNameOpen
class SubSameName : SameNameOpen() { var x = 1 }
