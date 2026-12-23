package a

class T {
    val repo = mockk<Repo>(relaxed = true)
    val ctx = mockk<Context>(relaxed = true)
    val context: Any = mockk(relaxed = true)
    val other: Repo = mockk(relaxed = true, name = "a")
    val s = spyk(Repo(), relaxed = true)
    val c = mockkClass(Repo::class, relaxed = true)
    val strict = mockk<Repo>()
    val off = mockk<Repo>(relaxed = false)
    val unit = mockk<Repo>(relaxUnitFun = true)
    lateinit var later: Repo
    fun f() { later = mockk(relaxed = true); mockWifiManager = mockk(relaxed = true); g(mockk(relaxed = true)); this.repo = mockk<Repo>(relaxed = true) }
}
