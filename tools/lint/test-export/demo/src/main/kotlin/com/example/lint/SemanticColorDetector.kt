package com.example.lint

import com.android.SdkConstants.ATTR_NAME
import com.android.SdkConstants.TAG_ITEM
import com.android.SdkConstants.TOOLS_URI
import com.android.resources.ResourceFolderType
import com.android.tools.lint.detector.api.Category
import com.android.tools.lint.detector.api.Implementation
import com.android.tools.lint.detector.api.Issue
import com.android.tools.lint.detector.api.ResourceXmlDetector
import com.android.tools.lint.detector.api.Scope
import com.android.tools.lint.detector.api.Severity
import com.android.tools.lint.detector.api.XmlContext
import org.w3c.dom.Attr
import org.w3c.dom.Element

/** The original of examples/ported/semantic_colors.rs, as that file's header gives it. */
class SemanticColorDetector : ResourceXmlDetector() {
    override fun appliesTo(folderType: ResourceFolderType) = folderType in setOf(
        ResourceFolderType.LAYOUT, ResourceFolderType.DRAWABLE, ResourceFolderType.VALUES, ResourceFolderType.COLOR)

    override fun getApplicableAttributes() = COLOR_ATTRIBUTES

    override fun visitAttribute(context: XmlContext, attribute: Attr) {
        if (attribute.namespaceURI == TOOLS_URI) return
        val palette = paletteName(attribute.value) ?: return
        context.report(ISSUE, attribute, context.getValueLocation(attribute),
            "Use a semantic colour token (`?attr/…`) instead of the palette colour `@color/$palette`")
    }

    override fun getApplicableElements() = listOf(TAG_ITEM)

    override fun visitElement(context: XmlContext, element: Element) {
        if (context.resourceFolderType != ResourceFolderType.VALUES) return
        val name = element.getAttribute(ATTR_NAME).substringAfter(':')
        if (name !in COLOR_ATTRIBUTES) return
        val palette = paletteName(element.textContent.trim()) ?: return
        context.report(ISSUE, element, context.getLocation(element),
            "Use a semantic colour token (`?attr/…`) instead of the palette colour `@color/$palette`")
    }

    // `blue_500`, `grey_50`, `palette_brand`: the palette's own names.
    private fun paletteName(value: String): String? {
        val name = value.removePrefix("@color/").takeIf { it != value } ?: return null
        return name.takeIf { PALETTE.matches(it) }
    }

    companion object {
        private val PALETTE = Regex("palette_\\w+|[a-z]+_\\d{2,3}")
        private val COLOR_ATTRIBUTES = listOf("textColor", "textColorHint", "background", "backgroundTint", "tint", "iconTint", "strokeColor", "cardBackgroundColor")
        @JvmField
        val ISSUE = Issue.create("SemanticColorToken", "Use a semantic colour token",
            "Palette colours (`@color/blue_500`) do not follow the theme (dark mode, brand variants); use the theme's semantic tokens (`?attr/colorPrimary`) instead.",
            Category.CORRECTNESS, 5, Severity.WARNING, Implementation(SemanticColorDetector::class.java, Scope.RESOURCE_FILE_SCOPE))
    }
}
