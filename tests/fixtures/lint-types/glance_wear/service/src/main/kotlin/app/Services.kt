package app

import android.content.Context
import androidx.glance.wear.AssociateWithGlanceWearWidget
import androidx.glance.wear.GlanceWearWidget
import androidx.glance.wear.GlanceWearWidgetService
import androidx.glance.wear.WearWidgetData
import androidx.glance.wear.core.WearWidgetParams

class MyWidget : GlanceWearWidget() {
    override suspend fun provideWidgetData(context: Context, params: WearWidgetParams): WearWidgetData = TODO()
}

// Not annotated: reported at the class's name.
class PlainService : GlanceWearWidgetService() {
    override val widget: GlanceWearWidget = MyWidget()
}

@AssociateWithGlanceWearWidget(MyWidget::class)
class AnnotatedService : GlanceWearWidgetService() {
    override val widget: GlanceWearWidget = MyWidget()
}

@androidx.glance.wear.AssociateWithGlanceWearWidget(MyWidget::class)
class QualifiedAnnotationService : GlanceWearWidgetService() {
    override val widget: GlanceWearWidget = MyWidget()
}

// Another annotation does not count.
@Suppress("unused")
class OtherAnnotationService : androidx.glance.wear.GlanceWearWidgetService() {
    override val widget: MyWidget = MyWidget()
}

abstract class AbstractService : GlanceWearWidgetService()

sealed class SealedService : GlanceWearWidgetService()

open class OpenService : GlanceWearWidgetService() {
    override val widget: GlanceWearWidget by lazy { MyWidget() }
}

// Through a class of the project; the annotation is not @Inherited, and is not looked for there.
class IndirectService : AbstractService() {
    override val widget: GlanceWearWidget = MyWidget()
}

class SealedChildService : SealedService() {
    override val widget: GlanceWearWidget = MyWidget()
}

@AssociateWithGlanceWearWidget(MyWidget::class)
abstract class AnnotatedAbstractService : GlanceWearWidgetService()

class ChildOfAnnotatedService : AnnotatedAbstractService() {
    override val widget: GlanceWearWidget = MyWidget()
}

object ObjectService : GlanceWearWidgetService() {
    override val widget: GlanceWearWidget = MyWidget()
}

class Outer {
    class Nested : GlanceWearWidgetService() {
        override val widget: GlanceWearWidget = MyWidget()
    }

    inner class Inner : GlanceWearWidgetService() {
        override val widget: GlanceWearWidget = MyWidget()
    }

    companion object : GlanceWearWidgetService() {
        override val widget: GlanceWearWidget = MyWidget()
    }

    private class PrivateNested : GlanceWearWidgetService() {
        override val widget: GlanceWearWidget = MyWidget()
    }
}

class WithNamedCompanion {
    companion object Named : GlanceWearWidgetService() {
        override val widget: GlanceWearWidget = MyWidget()
    }
}

fun local() {
    class LocalService : GlanceWearWidgetService() {
        override val widget: GlanceWearWidget = MyWidget()
    }
    LocalService()
}

val anonymous = object : GlanceWearWidgetService() {
    override val widget: GlanceWearWidget = MyWidget()
}

class HoldsAnonymous {
    fun service(): GlanceWearWidgetService = object : AbstractService() {
        override val widget: GlanceWearWidget = MyWidget()
    }
}

/** A KDoc before the class. */
@Suppress("unused") internal class `Quoted Service`(val name: String) : GlanceWearWidgetService() {
    override val widget: GlanceWearWidget = MyWidget()
}

@Suppress("GlanceWearWidgetAnnotationMissing")
class SuppressedService : GlanceWearWidgetService() {
    override val widget: GlanceWearWidget = MyWidget()
}

interface Marker

class LastSupertypeService : Marker, GlanceWearWidgetService() {
    override val widget: GlanceWearWidget = MyWidget()
}

class SecondaryConstructorService : GlanceWearWidgetService {
    constructor() : super()

    override val widget: GlanceWearWidget = MyWidget()
}

enum class Services { ONE, TWO }

class NoService : android.app.Service() {
    override fun onBind(intent: android.content.Intent?) = null
}
