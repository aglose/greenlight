package com.example

import androidx.lifecycle.Lifecycle
import com.other.*
import kotlinx.coroutines.test.runTest

class Uses {
    // The Java class of this package, not com.other's: a method, and no field.
    fun hidden() = runTest { Holder.setCurrentState(Lifecycle.State.STARTED) }

    fun value(h: Holder) = runTest { h.currentState = Lifecycle.State.STARTED }
}
