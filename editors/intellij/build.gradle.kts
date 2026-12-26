plugins {
    id("org.jetbrains.kotlin.jvm") version "2.1.0"
    id("org.jetbrains.intellij.platform") version "2.2.1"
}

group = "dev.greenlight"
// The plugin is released with the CLI. A release must never republish an old plugin version.
version = providers.fileContents(layout.projectDirectory.file("../../Cargo.toml")).asText.get()
    .lineSequence().first { it.startsWith("version = ") }.substringAfter('"').substringBefore('"')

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
                <li>Greenlight ${project.version} for Android Studio, IntelliJ IDEA Community, and IntelliJ IDEA Ultimate.</li>
                <li>Runs <code>greenlight check</code> on active Kotlin and XML files with unified <code>greenlight fix --all</code> quick fixes.</li>
            </ul>
        """.trimIndent()
    }

    signing {
        certificateChainFile = layout.file(providers.environmentVariable("JETBRAINS_CERTIFICATE_FILE").map { file(it) })
        privateKeyFile = layout.file(providers.environmentVariable("JETBRAINS_KEY_FILE").map { file(it) })
        password = providers.environmentVariable("JETBRAINS_PRIVATE_KEY_PASSWORD")
    }

    publishing {
        token = providers.environmentVariable("JETBRAINS_MARKETPLACE_TOKEN")
    }
}

// The platform plugin passes a file path without a producer dependency.
// On a clean build Gradle can otherwise skip verification before signing.
tasks.named("verifyPluginSignature") {
    dependsOn("signPlugin")
}
tasks.named("publishPlugin") {
    dependsOn("verifyPluginSignature")
}
