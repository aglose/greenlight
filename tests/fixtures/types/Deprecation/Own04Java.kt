package own04

import java.util.Date
import java.util.Observable

class MyDate : Date() {
    override fun getYear(): Int = 1
}

class Obs : Observable()

class Obs2 : java.util.Observable() {
    fun more(): Observable? = null
}

fun javaUse(s: String, c: Char, l: List<Int>, md: MyDate) {
    val a = c.toInt()
    val b = s.capitalize()
    val d = Date(0).year
    val e = Date(0).getYear()
    val f = Date(2020, 1, 1)
    val k = Character.isSpace('c')
    val m = java.lang.Integer(5)
    val n = Integer(5)
    val p = String(charArrayOf('a'))
    val q = s.decapitalize()
    val i = s.toUpperCase()
    val j = l.sumBy { it }
    val u = l.max()
    val y1 = md.getYear()
    val y2 = md.getMonth()
    val y3 = md.year
    val obs = Observable()
    val obs2 = java.util.Observable()
    val list: List<Observable> = emptyList()
    val any: Any = obs
    if (any is Observable) {}
    val dt = Date()
    dt.setYear(3)
    Date.parse("x")
    Date.UTC(1, 2, 3, 4, 5, 6)
    java.net.URLEncoder.encode("x", "UTF-8")
}

fun Observable.ext(): Observable = this
