package com.example.lint

import com.android.tools.lint.checks.infrastructure.TestFiles.xml
import com.android.tools.lint.detector.api.Detector
import com.android.tools.lint.detector.api.Issue
import greenlight.lintexport.GreenlightLintDetectorTest

/** XML resource cases of the demonstration suite: positive, suppressed with tools:ignore, clean. */
class SemanticColorDetectorTest : GreenlightLintDetectorTest() {
    override fun getDetector(): Detector = SemanticColorDetector()

    override fun getIssues(): List<Issue> = listOf(SemanticColorDetector.ISSUE)

    fun testPaletteColours() {
        lint().files(
            xml(
                "res/layout/main.xml",
                """
                <LinearLayout xmlns:android="http://schemas.android.com/apk/res/android"
                    android:layout_width="match_parent"
                    android:layout_height="match_parent">
                    <TextView
                        android:layout_width="wrap_content"
                        android:layout_height="wrap_content"
                        android:textColor="@color/blue_500" />
                </LinearLayout>
                """
            ).indented(),
            xml(
                "res/values/styles.xml",
                """
                <resources>
                    <style name="Title">
                        <item name="android:textColor">@color/palette_brand</item>
                    </style>
                </resources>
                """
            ).indented()
        ).run().expect(
            """
            res/layout/main.xml:7: Warning: Use a semantic colour token (?attr/…) instead of the palette colour @color/blue_500 [SemanticColorToken]
                    android:textColor="@color/blue_500" />
                                       ~~~~~~~~~~~~~~~
            res/values/styles.xml:3: Warning: Use a semantic colour token (?attr/…) instead of the palette colour @color/palette_brand [SemanticColorToken]
                    <item name="android:textColor">@color/palette_brand</item>
                    ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
            0 errors, 2 warnings
            """
        )
    }

    /** The same palette colour as testPaletteColours, silenced with tools:ignore. */
    fun testToolsIgnore() {
        lint().files(
            xml(
                "res/layout/main.xml",
                """
                <LinearLayout xmlns:android="http://schemas.android.com/apk/res/android"
                    xmlns:tools="http://schemas.android.com/tools"
                    android:layout_width="match_parent"
                    android:layout_height="match_parent">
                    <TextView
                        android:layout_width="wrap_content"
                        android:layout_height="wrap_content"
                        android:textColor="@color/blue_500"
                        tools:ignore="SemanticColorToken" />
                </LinearLayout>
                """
            ).indented()
        ).run().expectClean()
    }

    /** The unsuppressed twin of testToolsIgnore: the finding the suppression hides. */
    fun testToolsIgnoreTwinReports() {
        lint().files(
            xml(
                "res/layout/main.xml",
                """
                <LinearLayout xmlns:android="http://schemas.android.com/apk/res/android"
                    xmlns:tools="http://schemas.android.com/tools"
                    android:layout_width="match_parent"
                    android:layout_height="match_parent">
                    <TextView
                        android:layout_width="wrap_content"
                        android:layout_height="wrap_content"
                        android:textColor="@color/blue_500"
                        tools:ignore="HardcodedText" />
                </LinearLayout>
                """
            ).indented()
        ).run().expect(
            """
            res/layout/main.xml:8: Warning: Use a semantic colour token (?attr/…) instead of the palette colour @color/blue_500 [SemanticColorToken]
                    android:textColor="@color/blue_500"
                                       ~~~~~~~~~~~~~~~
            0 errors, 1 warning
            """
        )
    }

    fun testSemanticTokensAreClean() {
        lint().files(
            xml(
                "res/layout/main.xml",
                """
                <LinearLayout xmlns:android="http://schemas.android.com/apk/res/android"
                    xmlns:tools="http://schemas.android.com/tools"
                    android:layout_width="match_parent"
                    android:layout_height="match_parent">
                    <TextView
                        android:layout_width="wrap_content"
                        android:layout_height="wrap_content"
                        android:textColor="?attr/colorPrimary"
                        android:background="@color/surface"
                        tools:textColor="@color/blue_500" />
                </LinearLayout>
                """
            ).indented(),
            xml(
                "res/values/styles.xml",
                """
                <resources>
                    <style name="Title">
                        <item name="android:textColor">?attr/colorOnSurface</item>
                    </style>
                </resources>
                """
            ).indented()
        ).run().expectClean()
    }
}
