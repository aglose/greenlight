package customuse

import custom.Deprecated

@Deprecated("not the real one") fun notReal() {}
@Deprecated("not the real one") class NotReal

fun useCustom(n: NotReal?) { notReal(); NotReal() }
