package kc

fun testImplicit() {
  val set = mutableSetOf<String>()
  set.add("hi")
  set.remove("hi") // Member
}
