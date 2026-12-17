package a
class Lib {
  fun ext() {}
  fun other() {}
  fun renamed() {}
  fun n(x: String) {}
  fun both(x: String) {}
}
class Host {
  fun n(x: String) {}
  fun work(l: Lib) {
    with(l) { this.n("a") }
    l.apply { this.n("b") }
    l.run { this.n("c") }
    this.n("d")
    this@Host.n("e")
    val f: Lib.() -> Unit = { this.n("f") }
    f(l)
  }
}
