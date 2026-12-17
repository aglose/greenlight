package kc

import kotlin.collections.remove as extRemove

fun testAlias() {
  val set = mutableSetOf<String>()
  set.add("hi")
  set.extRemove("hi") // Extension
}
