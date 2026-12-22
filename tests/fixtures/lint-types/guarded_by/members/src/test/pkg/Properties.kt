package test.pkg

import androidx.annotation.GuardedBy

// Which declarations a property's `@GuardedBy` guards: its backing field, which a private property
// with default accessors is read by, and which the accessors of any other property read.
open class Properties(
    @GuardedBy("lock") private var ctorPrivate: Int,
    @GuardedBy("lock") val ctorPublic: Int,
    @field:GuardedBy("lock") private val ctorField: Int,
    @get:GuardedBy("lock") val ctorGet: Int,
    @GuardedBy("lock") plain: Int,
) {
    val lock = Any()

    @GuardedBy("lock") private var priv = 0

    @GuardedBy("lock") var pub = 0

    @GuardedBy("lock") val pubVal = 0

    @GuardedBy("lock") protected var prot = 0

    @GuardedBy("lock") internal var intern = 0

    @GuardedBy("lock") private lateinit var late: String

    @GuardedBy("lock") lateinit var latePub: String

    @GuardedBy("lock") @JvmField var jvmField = 0

    @GuardedBy("lock") private val lazyPriv by lazy { 1 }

    @GuardedBy("lock") val lazyPub by lazy { 1 }

    @GuardedBy("lock") private var privSetter = 0
        private set

    @GuardedBy("lock") var pubPrivSet = 0
        private set

    @GuardedBy("lock") private val privGetter: Int
        get() = 1

    @GuardedBy("lock") private var privAccessors: Int = 0
        get() = field + 1
        set(value) {
            field = value
        }

    @get:GuardedBy("lock") @set:GuardedBy("lock") var both = 0

    @get:GuardedBy("lock") var onlyGet = 0

    @set:GuardedBy("lock") var onlySet = 0

    @field:GuardedBy("lock") var onlyField = 0

    @GuardedBy("lock") private val isReady = false

    @GuardedBy("lock") val isPublic = false

    @GuardedBy("lock") val URL = ""

    @GuardedBy("lock") private val mStuff = mutableListOf<String>()

    @GuardedBy("lock") private fun privFun() = 1

    @GuardedBy("lock") fun pubFun() = 1

    var accessorAnnotated: Int
        @GuardedBy("lock") get() = 1
        @GuardedBy("lock") set(value) {}

    fun reads() {
        println(ctorPrivate)
        println(ctorPublic)
        println(ctorField)
        println(ctorGet)
        println(priv)
        println(pub)
        println(pubVal)
        println(prot)
        println(intern)
        println(late)
        println(latePub)
        println(jvmField)
        println(lazyPriv)
        println(lazyPub)
        println(privSetter)
        println(pubPrivSet)
        println(privGetter)
        println(privAccessors)
        println(both)
        println(onlyGet)
        println(onlySet)
        println(onlyField)
        println(isReady)
        println(isPublic)
        println(URL)
        println(mStuff)
        println(privFun())
        println(pubFun())
        println(accessorAnnotated)
    }

    fun writes() {
        ctorPrivate = 1
        priv = 1
        pub = 1
        prot = 1
        intern = 1
        late = ""
        latePub = ""
        jvmField = 1
        privSetter = 1
        pubPrivSet = 1
        privAccessors = 1
        both = 1
        onlyGet = 1
        onlySet = 1
        onlyField = 1
        accessorAnnotated = 1
    }

    fun readWrites() {
        priv++
        priv += 1
        both++
        both += 1
        onlyGet++
        onlyGet += 1
        onlySet++
        onlySet += 1
        --onlySet
        accessorAnnotated++
        jvmField++
        jvmField += 1
        ctorPrivate++
        ctorPrivate += 1
    }

    // Constructors and initializers are free to touch guarded state.
    private val copy = priv
    private val lambda = { priv }

    init {
        priv = 1
        println(priv)
        run { priv = 2 }
        val later = { priv = 2 }
    }

    constructor() : this(1, 2, 3, 4, 5) {
        priv = 1
        println(mStuff)
    }
}

class Sub : Properties() {
    fun reads() {
        println(prot)
        println(pubFun())
        println(both)
        println(jvmField)
        prot = 1
        both = 1
    }

    override fun toString(): String = "$both $jvmField"
}
