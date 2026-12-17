package kc

import kotlin.collections.remove // technically unused yet explicit import

fun testExplicit() {
  val set = mutableSetOf<String>()
  set.add("hi")
  set.remove("hi") // Member
}
