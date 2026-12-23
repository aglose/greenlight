package test.pkg.inf

class U1 { fun u(a: A1) { a.a.use(); a.b.use(); a.c.use(); a.d.use(); a.e.use(); a.f.use(); a.g.use(); a.a.size } }
class U2 { fun u(a: A2, s: Sup) { a.a.use(); a.b.use(); a.c.use(); a.d.use(); s.d.use(); a.a.size; a.b.size } }
class U3 { fun u(a: A3, n: A3.N) { a.a.use(); A3.b.use(); n.a.use(); n.a.size } }
class U4 { fun u(a: A4) { a.a.use(); a.b.use(); a.c.use(); a.d().use(); a.e().use(); a.a.size } }
class U5 { fun u(a: A5) { a.a.use(); a.b.use(); a.c.use(); a.d.use(); a.e.use(); a.c.more.use() } }
class U6 { fun u(a: A6) { a.a.use(); a.b.value.use(); a.c[0].use(); a.d.use(); a.e.use(); a.g.use() } }
class U7 { fun u(a: A7) { a.a.use(); make().use(); mk().use(); over(1).use(); over("").use(); Thing().use(); Thing2(1).use() } }
