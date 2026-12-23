package com.other

import kotlinx.coroutines.test.runTest

fun sameTop(h: Any2) = runTest { h.currentState = STARTED }
fun sameConst(h: Any2) = runTest { h.currentState = CREATED }
fun samePlain(h: Any2) = runTest { h.currentState = RESUMED }
