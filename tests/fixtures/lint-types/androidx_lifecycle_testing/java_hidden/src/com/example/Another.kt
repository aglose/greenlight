package com.example

import androidx.lifecycle.Lifecycle
import com.other.*
import kotlinx.coroutines.test.runTest

fun another() = runTest { Another.currentState = Lifecycle.State.STARTED }
