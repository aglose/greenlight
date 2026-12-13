package com.example.lint

import com.android.resources.ResourceFolderType
import com.android.tools.lint.detector.api.Category
import com.android.tools.lint.detector.api.Implementation
import com.android.tools.lint.detector.api.Issue
import com.android.tools.lint.detector.api.ResourceXmlDetector
import com.android.tools.lint.detector.api.Scope
import com.android.tools.lint.detector.api.Severity
import com.android.tools.lint.detector.api.XmlContext
import org.w3c.dom.Attr

/** Use semantic theme tokens, not raw palette colours. */
class SemanticColorDetector : ResourceXmlDetector() {
    override fun appliesTo(folderType: ResourceFolderType): Boolean =
        folderType == ResourceFolderType.LAYOUT || folderType == ResourceFolderType.DRAWABLE

    override fun getApplicableAttributes(): Collection<String> = ATTRIBUTES

    override fun visitAttribute(context: XmlContext, attribute: Attr) {
        val value = attribute.value
        if (value.startsWith("@color/palette_")) {
            context.report(RAW_COLOR, attribute, context.getValueLocation(attribute), "Use a semantic colour token")
        }
    }

    companion object {
        private val ATTRIBUTES = listOf("textColor", "background", "tint")

        private val IMPL = Implementation(SemanticColorDetector::class.java, Scope.RESOURCE_FILE_SCOPE)

        val RAW_COLOR = Issue.create(
            id = "RawPaletteColor",
            briefDescription = "Raw palette colour",
            explanation = "Colours must come from the theme.\n" +
                "A raw palette colour does not follow dark mode.",
            category = Category.USABILITY,
            priority = 4,
            severity = Severity.FATAL,
            implementation = IMPL,
        )

        val RAW_COLOR_TEXT = Issue.create(
            "RawPaletteColorText",
            "Raw palette colour in text",
            """Text colours must come from the theme.""",
            Category.A11Y,
            3,
            Severity.INFORMATIONAL,
            IMPL,
        )
    }
}
