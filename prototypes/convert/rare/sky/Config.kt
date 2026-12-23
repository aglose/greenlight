package at.hannibal2.skyhanni.config.features.misc

class MiscConfig {
    @ConfigOption(name = "A", desc = "a")
    @ConfigEditorBoolean
    var missing: Boolean = true

    @Expose
    @ConfigOption(name = "B", desc = "b")
    var fine: Boolean = true

    @ConfigOption(name = "C", desc = "c")
    @ConfigEditorInfoText
    var info: String = ""

    @Expose
    @ConfigOption(name = "D", desc = "d")
    @ConfigEditorButton(buttonText = "x")
    var button: Runnable = Runnable { }

    @Expose
    private val hidden = 1

    @Expose
    val computed: Int
        get() { return 3 }

    @Expose
    val short: Int get() = 3

    @Expose
    @Transient
    var transient = 1

    @Transient
    var onlyTransient = 1

    val byLazy by lazy { 1 }
    private val plain = 2
    lateinit var late: String

    fun f() { @Expose val local = 1; val other = 2 }
}
