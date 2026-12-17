package kc

import another.pkg.bar // random import

fun testRandom() {
  val set = mutableSetOf<String>()
  set.add("hi")
  set.remove("hi") // Member
}
