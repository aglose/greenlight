plugins {
    id("com.android.application")
}

android {
    namespace = "test.transformed"
    compileSdk = 37
    defaultConfig {
        minSdk = 30
        targetSdk = 31
    }
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}

abstract class AddWatch : DefaultTask() {
    @get:InputFile abstract val merged: RegularFileProperty
    @get:OutputFile abstract val updated: RegularFileProperty
    @TaskAction fun run() = updated.get().asFile.writeText(merged.get().asFile.readText().replace("<application", "<uses-feature android:name=\"android.hardware.type.\u0077atch\" /><application").replace("</manifest>", "<uses-feature android:name=\"android.hardware.type.\u0077atch\" /></manifest>"))
}
androidComponents {
    onVariants { variant ->
        val task = tasks.register<AddWatch>("${variant.name}AddWatch")
        variant.artifacts.use(task).wiredWithFiles(AddWatch::merged, AddWatch::updated).toTransform(com.android.build.api.artifact.SingleArtifact.MERGED_MANIFEST)
    }
}
