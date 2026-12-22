package test.pkg.exp

import androidx.annotation.GuardedBy

expect class Two() { fun lock() }
@GuardedBy("this") expect fun top()
expect fun top2()
expect val tv: Int
expect class Al
