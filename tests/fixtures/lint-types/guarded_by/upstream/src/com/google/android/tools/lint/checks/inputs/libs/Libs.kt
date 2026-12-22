package com.google.android.tools.lint.checks.inputs.libs

import com.google.errorprone.annotations.concurrent.GuardedBy

inline fun Int.unsafeLambdaFun(noinline unsafeLambda: (Int) -> Unit) {
  unsafeLambda(this)
}

inline fun mixedLambdaFun(
  safeLambda: () -> Unit,
  noinline noInlineLambda: () -> Unit,
  crossinline crossInlineLambda: () -> Unit,
) {
  safeLambda()
}

private class InternalLockClass

@GuardedBy("InternalLockClass.class") fun guardedByInternalClass() {}
