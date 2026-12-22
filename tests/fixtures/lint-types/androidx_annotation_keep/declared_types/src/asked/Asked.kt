package asked

// A variable the condition around it looks at has no value for the detector, except in a template.
class Asked {
    fun a() { val n = "a.b.A"; if (n.isEmpty()) { Class.forName("$n") } }
    fun b() { val n = "a.b.B"; if (n.isEmpty()) { Class.forName(n) } }
    fun c() { val n = "a.b.C"; if (n.isEmpty()) { Class.forName("""${n}""") } }
    fun d() { val n = "a.b.D"; if (n.isEmpty()) { Class.forName("x.$n") } }
    fun e() { val n = "a.b.E"; if (n.isEmpty()) { Class.forName("$n.x") } }
    fun f() { val n = "a.b.F"; Class.forName("$n") }
}
