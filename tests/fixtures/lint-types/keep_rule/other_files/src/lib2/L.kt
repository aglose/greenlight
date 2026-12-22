package lib2
const val A = "a.b.LibA"
const val B = "a.b." + "LibB"
const val C = A + "C"
const val D = """a.b.LibD"""
const val E = "a.b\$E"
const val F = 5
const val G = "a.b.$F"
class Impl { fun x() {} }
class MyLoader : ClassLoader() { override fun loadClass(name: String): Class<*> = super.loadClass(name) }
object Reflect { fun forName(s: String): Class<*> = Impl::class.java; fun getMethod(s: String) = 1; fun newInstance() = 2; val methods = 3 }
