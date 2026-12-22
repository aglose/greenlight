package app.shapes

import androidx.glance.wear.*
import app.MyWidget

typealias Service = GlanceWearWidgetService
typealias Association = AssociateWithGlanceWearWidget

class TypealiasSuperclass : Service() {
    override val widget: GlanceWearWidget = MyWidget()
}

@Association(MyWidget::class)
class TypealiasAnnotation : Service() {
    override val widget: GlanceWearWidget = MyWidget()
}

class One : Service() { override val widget: GlanceWearWidget = MyWidget() }; class Two : Service() { override val widget: GlanceWearWidget = MyWidget() }

@Deprecated("") @[Suppress("unused") AssociateWithGlanceWearWidget(MyWidget::class)] internal class AnnotationInList : Service() {
    override val widget: GlanceWearWidget = MyWidget()
}

@[Suppress("unused") Deprecated("")]
class OtherAnnotationsInList : Service() {
    override val widget: GlanceWearWidget = MyWidget()
}

@`AssociateWithGlanceWearWidget`(MyWidget::class)
class EscapedAnnotation : Service() {
    override val widget: GlanceWearWidget = MyWidget()
}

class Companions {
    @Suppress("unused")
    private companion
    object : Service() {
        override val widget: GlanceWearWidget = MyWidget()
    }

    val holder = object : Any() {
        inner class InAnonymous : Service() {
            override val widget: GlanceWearWidget = MyWidget()
        }
    }
}

class AnnotatedCompanion {
    @AssociateWithGlanceWearWidget(MyWidget::class)
    companion object : Service() {
        override val widget: GlanceWearWidget = MyWidget()
    }
}

class AnnotatedMembers : Service() {
    @AssociateWithGlanceWearWidget(MyWidget::class)
    class NotTheService

    override val widget: GlanceWearWidget = MyWidget()
}

class AnnotatedConstructor @Suppress("unused") constructor() : Service() {
    override val widget: GlanceWearWidget = MyWidget()
}

class AnnotatedSupertype : @AssociateWithGlanceWearWidget(MyWidget::class) Service() {
    override val widget: GlanceWearWidget = MyWidget()
}

data class DataService(val name: String) : Service() {
    override val widget: GlanceWearWidget = MyWidget()
}

data object DataObjectService : Service() {
    override val widget: GlanceWearWidget = MyWidget()
}

enum class Kinds(val service: GlanceWearWidgetService) {
    FIRST(object : Service() {
        override val widget: GlanceWearWidget = MyWidget()
    }) {
        inner class InEntry : Service() {
            override val widget: GlanceWearWidget = MyWidget()
        }

        override fun use() {
            class LocalInEntry : Service() {
                override val widget: GlanceWearWidget = MyWidget()
            }
        }
    }, ;

    open fun use() {
        class LocalInEnum : Service() {
            override val widget: GlanceWearWidget = MyWidget()
        }
    }
}
