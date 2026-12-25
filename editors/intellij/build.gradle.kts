plugins {
    id("org.jetbrains.kotlin.jvm") version "2.1.0"
    id("org.jetbrains.intellij.platform") version "2.2.1"
}

group = "dev.greenlight"
version = "0.6.3"

repositories {
    mavenCentral()
    intellijPlatform {
        defaultRepositories()
    }
}

dependencies {
    intellijPlatform {
        // Target IntelliJ Platform Community so the plugin installs on Android Studio,
        // IntelliJ IDEA Community, and IntelliJ IDEA Ultimate without requiring Ultimate's LSP API.
        intellijIdeaCommunity("2024.3")
    }
}

kotlin {
    jvmToolchain(21)
}

intellijPlatform {
    pluginConfiguration {
        ideaVersion {
            sinceBuild = "243"
            untilBuild = provider { null }
        }
        changeNotes = """
            <ul>
                <li>0.6.3: Initial JetBrains Marketplace-ready release for Android Studio, IntelliJ IDEA Community, and IntelliJ IDEA Ultimate.</li>
                <li>Runs <code>greenlight check</code> on active Kotlin and XML files with unified <code>greenlight fix --all</code> quick fixes.</li>
            </ul>
        """.trimIndent()
    }

    publishing {
        token = providers.environmentVariable("JETBRAINS_MARKETPLACE_TOKEN")
    }
}
