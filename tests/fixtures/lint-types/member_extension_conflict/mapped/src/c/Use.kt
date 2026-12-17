package c
import java.io.File
fun String.isEmpty(): Boolean = true
fun String.trim(): String = this
fun String.getBytes(): ByteArray = ByteArray(0)
fun String.charAt(i: Int): Char = 'a'
fun String.concat(s: String): String = s
fun String.plus(s: String): String = s
fun String.compareTo(s: String): Int = 0
fun String.get(i: Int): Char = 'a'
fun String.subSequence(a: Int, b: Int): CharSequence = this
fun String.indexOf(s: String): Int = 0
fun String.equals(o: Any?): Boolean = false
fun List<String>.get(i: Int): String = ""
fun List<String>.isEmpty(): Boolean = true
fun List<String>.contains(s: String): Boolean = true
fun List<String>.indexOf(s: String): Int = 0
fun MutableList<String>.add(s: String): Boolean = true
fun ArrayList<String>.ensureCapacity(i: Int) {}
fun ArrayList<String>.add(s: String): Boolean = true
fun Map<String, Int>.get(k: String): Int? = null
fun Map<String, Int>.containsKey(k: String): Boolean = true
fun HashMap<String, Int>.get(k: String): Int? = null
fun Int.plus(o: Int): Int = 0
fun Int.toLong(): Long = 0
fun Int.compareTo(o: Int): Int = 0
fun Long.plus(o: Long): Long = 0
fun StringBuilder.append(s: String): StringBuilder = this
fun Any.notify() {}
fun Any.getClass(): Any = this
fun File.notify() {}
fun File.getClass(): Any = this
fun File.wait() {}
fun File.toString(): String = ""
fun File.getName(): String = ""
fun Throwable.printStackTrace() {}
fun Exception.printStackTrace() {}
fun Throwable.getStackTrace(): Any = this
fun CharSequence.length(): Int = 0
fun Array<String>.get(i: Int): String = ""
fun Array<String>.clone(): Array<String> = this
fun IntArray.get(i: Int): Int = 0
fun Char.code(): Int = 0
fun Enum<*>.ordinal(): Int = 0
fun use(s: String, l: List<String>, ml: MutableList<String>, al: ArrayList<String>, m: Map<String, Int>, hm: HashMap<String, Int>, i: Int, j: Long, sb: StringBuilder, f: File, t: Throwable, ex: Exception, cs: CharSequence, arr: Array<String>, ia: IntArray, any: Any) {
  s.isEmpty()
  s.trim()
  s.getBytes()
  s.charAt(0)
  s.concat("x")
  s.plus("x")
  s.compareTo("x")
  s.get(0)
  s.subSequence(0, 1)
  s.indexOf("x")
  s.equals("x")
  l.get(0)
  l.isEmpty()
  l.contains("x")
  l.indexOf("x")
  ml.add("x")
  al.ensureCapacity(1)
  al.add("x")
  m.get("x")
  m.containsKey("x")
  hm.get("x")
  i.plus(1)
  i.toLong()
  i.compareTo(1)
  j.plus(1L)
  sb.append("x")
  any.notify()
  any.getClass()
  f.notify()
  f.getClass()
  f.wait()
  f.toString()
  f.getName()
  t.printStackTrace()
  ex.printStackTrace()
  t.getStackTrace()
  cs.length()
  arr.get(0)
  arr.clone()
  ia.get(0)
}
