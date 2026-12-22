package a.suppressservice

import android.annotation.SuppressLint
import androidx.glance.wear.GlanceWearWidget
import androidx.glance.wear.GlanceWearWidgetService

//noinspection GlanceWearWidgetAnnotationMissing
class A : GlanceWearWidgetService() {
    override val widget: GlanceWearWidget get() = TODO()
}

@SuppressLint("GlanceWearWidgetAnnotationMissing")
class B : GlanceWearWidgetService() {
    override val widget: GlanceWearWidget get() = TODO()
}

@Suppress("GlanceWearWidgetAnnotationMissing")
class C {
    class D : GlanceWearWidgetService() {
        override val widget: GlanceWearWidget get() = TODO()
    }
}

/** noinspection GlanceWearWidgetAnnotationMissing */
class E : GlanceWearWidgetService() {
    override val widget: GlanceWearWidget get() = TODO()
}

// noinspection GlanceWearWidgetAnnotationMissing
@Deprecated("")
class F : GlanceWearWidgetService() {
    override val widget: GlanceWearWidget get() = TODO()
}

@Deprecated("")
// noinspection GlanceWearWidgetAnnotationMissing
class G : GlanceWearWidgetService() {
    override val widget: GlanceWearWidget get() = TODO()
}

class H : @Suppress("GlanceWearWidgetAnnotationMissing") GlanceWearWidgetService() {
    override val widget: GlanceWearWidget get() = TODO()
}

class I {
    @Suppress("GlanceWearWidgetAnnotationMissing")
    companion object : GlanceWearWidgetService() {
        override val widget: GlanceWearWidget get() = TODO()
    }
}
