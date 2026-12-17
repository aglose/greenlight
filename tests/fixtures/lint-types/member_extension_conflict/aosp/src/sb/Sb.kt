package sb

fun test(p: List<Any>): String {
  val sb = StringBuilder()
  for (item in p) {
    sb.append(" | ")
    sb.append(item)
  }
  return sb.toString()
}
