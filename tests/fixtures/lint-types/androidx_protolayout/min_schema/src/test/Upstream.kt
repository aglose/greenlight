package test

import android.os.Build
import androidx.annotation.RequiresApi
import androidx.wear.protolayout.expression.RequiresSchemaVersion

// The cases of the detector's own tests.
@RequiresSchemaVersion(major = 1, minor = 0)
class Old {
    @RequiresSchemaVersion(major = 1, minor = 0)
    fun bar() {}

    fun baz() { bar() }
}

@RequiresSchemaVersion(major = 1, minor = 200)
class WithAnnotation {
    fun unAnnotatedMethod() {}

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun annotatedMethod() {}

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun unreferencedMethod() {}

    companion object {
        @RequiresSchemaVersion(major = 1, minor = 200)
        const val ANNOTATED_CONST = 10
    }
}

class Bar {
    private val withAnnotation = WithAnnotation()
    private val fieldAssignment = withAnnotation.annotatedMethod()

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun bar() {}

    fun baz() {
        bar()
        withAnnotation.unAnnotatedMethod()
        withAnnotation.annotatedMethod()
        val b = WithAnnotation.ANNOTATED_CONST
    }

    fun checked() {
        if (Build.VERSION.SDK_INT >= 33) {
            bar()
            withAnnotation.unAnnotatedMethod()
            withAnnotation.annotatedMethod()
        }
    }
}

class BarK {
    @RequiresSchemaVersion(major = 1, minor = 200)
    private val fieldAssignment = bar()

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun bar() = 1

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun baz2() { bar() }

    @RequiresSchemaVersion(major = 1, minor = 300)
    fun baz3() { bar() }
}

@RequiresApi(33)
class BazK {
    private val fieldAssignment = bar()

    @RequiresSchemaVersion(major = 1, minor = 200)
    fun bar() = 1

    @RequiresApi(30)
    fun baz2() { bar() }

    @RequiresApi(34)
    fun baz3() { bar() }

    fun baz4() { fontSettings() }

    @RequiresApi(34)
    fun baz5() { fontSettings() }
}

@RequiresSchemaVersion(major = 1, minor = 300)
fun fontSettings() = 3
