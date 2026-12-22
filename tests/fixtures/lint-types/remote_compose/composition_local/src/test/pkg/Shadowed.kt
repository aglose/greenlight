package test.pkg

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity

class Holds {
    val LocalDensity = 1f
    val LocalContext = 2f

    @Composable
    @RemoteComposable
    fun Members() {
        use(LocalDensity, this.LocalContext)
        use(LocalConfiguration) // reported
    }
}

@Composable
@RemoteComposable
fun Parameters(LocalDensity: Float, holds: Holds) {
    use(LocalDensity)
    val LocalContext = 1
    use(LocalContext)
    use(holds.LocalDensity)
    use(holds.LocalDensity, holds.LocalContext, LocalConfiguration) // the last
}

@Composable
@RemoteComposable
fun Receivers(holds: Holds) {
    with(holds) {
        use(LocalDensity) // the member
        use(LocalConfiguration) // reported
    }
    use(LocalDensity) // reported
    listOf(1f).forEach { LocalDensity -> use(LocalDensity) }
    holds.apply { use(LocalDensity) }
}

@Composable
@RemoteComposable
fun Holds.ReceiverMember() {
    use(LocalDensity)
    use(LocalConfiguration) // reported
}

@Composable
@RemoteComposable
fun Calls() {
    LocalDensity() // no such function
    use(LocalDensity = 1)
    LocalDensity@ use(1)
}

fun use(LocalDensity: Int) {
}
