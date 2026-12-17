package tostr

fun test() {
  42.toString()
  // Any?.toString() extension
  (0 as Int?).toString()
  (0 as Int?)?.toString()
}
