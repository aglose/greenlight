package test.pkg

import com.intellij.psi.PsiClass
import com.intellij.psi.PsiElement
import com.intellij.psi.PsiModifier
import com.intellij.psi.PsiModifierListOwner
import org.jetbrains.uast.UClass
import org.jetbrains.uast.UElement
import org.jetbrains.uast.UMethod
import org.jetbrains.uast.UParameter
import org.jetbrains.uast.UVariable

fun PsiElement.extPsi() {}
fun PsiClass.extClass(): Boolean = true
fun PsiModifierListOwner.extOwner() {}
fun UElement.extU() {}
fun <T : PsiElement> T.extGen() {}
val PsiElement.extProp: Int get() = 0

class Holder(val c: UClass?)

fun members(c: UClass, m: UMethod, e: UElement, p: UParameter, v: UVariable) {
    c.containingFile
    c.getContainingFile()
    c.constructors
    c.isEnum
    c.isInterface
    c.text
    c.name
    c.qualifiedName
    c.findMethodsByName("x", true)
    c.hasModifierProperty(PsiModifier.FINAL)
    c.modifierList
    c.getAnnotation("x")
    c.hasAnnotation("x")
    c.annotations
    c.interfaces
    c.superClass
    c.javaPsi
    c.sourcePsi
    c.uastParent
    c.methods
    c.fields
    c.innerClasses
    c.isValid
    c.textRange
    c.parent
    c.toString()
    c.hashCode()
    m.name
    m.body
    m.containingClass
    m.returnType
    m.parameterList
    m.isConstructor
    m.findSuperMethods()
    m.hasModifierProperty(PsiModifier.STATIC)
    m.modifierList
    p.name
    p.type
    p.typeElement
    v.name
    v.type
    v.initializer
    v.uastInitializer
    e.asSourceString()
    e.sourcePsi
}

fun shapes(c: UClass, cn: UClass?, h: Holder, ms: List<UMethod>) {
    cn?.containingFile
    cn!!.containingFile
    h.c?.containingFile
    (c).containingFile
    c.containingFile.name
    c.containingFile?.virtualFile
    ms.first().containingClass
    ms[0].containingClass?.name
    ms.forEach { it.containingClass }
    with(c) { containingFile }
    c.apply { this.containingFile }
}

fun extensions(c: UClass, cn: UClass?, m: UMethod) {
    c.extPsi()
    c.extClass()
    cn?.extPsi()
    c.extOwner()
    c.extU()
    c.extGen()
    c.extProp
    m.extPsi()
    with(c) { extPsi() }
}

fun UClass.implicitReceiver() {
    containingFile
    extPsi()
    this.extPsi()
}
