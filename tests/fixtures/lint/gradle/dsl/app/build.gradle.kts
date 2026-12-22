plugins {
    id("com.android.application")
}

android {
    namespace = "test.app"
    compileSdk = 37
    defaultConfig {
        minSdk = 15
        targetSdk = 34
        versionCode = 2000000000
        applicationIdSuffix = "debug"
    }
    lint {
        checkOnly += listOf("AnnotationProcessorOnCompilePath", "UseOfBundledGooglePlayServices", "ChromeOsAbiSupport", "DataBindingWithoutKapt", "GradleDeprecated", "GradleDeprecatedConfiguration", "BomWithoutPlatform", "KtxExtensionAvailable", "DevModeObsolete", "HighAppVersionCode", "InstantAppDeprecation", "JavaPluginLanguageLevel", "JcenterRepositoryObsolete", "MinSdkTooLow", "GradlePath", "GradleDynamicVersion", "StringShouldBeInt", "OldTargetApi", "ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion")
        abortOnError = false
        xmlReport = true
    }
}

val probe by configurations.creating
val probeImplementation by configurations.creating
val probeCompile by configurations.creating
val probeApi by configurations.creating
val probeCompileOnly by configurations.creating
val probeAnnotationProcessor by configurations.creating
val kaptProbe by configurations.creating
val dep = "11.0.0"
val grp = "com.google.android.gms"

dependencies {
    // bundled play services
    probe("com.google.android.gms:play-services:6.5.0")
    probe("com.google.android.gms:play-services:6.4.99")
    probe("com.google.android.gms:play-services:11.+")
    probe("com.google.android.gms:play-services:+")
    probe("com.google.android.gms:play-services:6.5.0-beta")
    probe("com.google.android.gms:play-services:6.5")
    probe("com.google.android.gms:play-services:7")
    probe("com.google.android.gms:play-services:[6.0,6.4]")
    probe("com.google.android.gms:play-services:8.0!!")
    probe("com.google.android.gms:play-services")
    probe("com.google.android.gms:play-services:8.0@aar")
    probe("com.google.android.gms:play-services:8.0:cls")
    probe(platform("com.google.android.gms:play-services:8.0.1"))
    probe(group = "com.google.android.gms", name = "play-services", version = "8.0.2")
    probe("com.google.android.gms", "play-services", "8.0.3")
    probe("com.google.android.gms:play-services:" + "8.0.4")
    // instant apps
    probe("com.google.android.gms:play-services-instantapps:17.0.0")
    probe("com.google.android.gms:play-services-instantapps")
    probe(platform("com.google.android.gms:play-services-instantapps:16.0.0"))
    // appindexing / fido
    probe("com.google.android.gms:play-services-appindexing:9.8.0")
    probe("com.google.android.gms:play-services-appindexing:+")
    // dynamic versions
    probe("com.example:a:1.+")
    probe("com.example:b:+")
    probe("com.example:c:1.0.+@aar")
    probe("com.example:d:1.0+")
    probe("com.example:e:1.+:sources")
    probe("com.example:f:1.+!!")
    probe("com.example:g:[1.0,2.0)")
    probe("com.example:h:[1.0,+)")
    probe("com.example:i:1.+!!1.2")
    probe("com.example:j:+!!")
    probe("com.example:k")
    probe("com.example:l:1.0-+")
    probe(platform("com.example:n:3.+"))
    probe(testFixtures("com.example:o:3.+"))
    probe(enforcedPlatform("com.example:p:3.+"))
    probe("com.example:q:" + "3.+")
    probe("""com.example:r:3.+""")
    probe("com.example:s:3.+ ")
    probe(" com.example:t:3.+")
    probe("com.example:u:3.+") { because("x") }
    probe("com.example:v:latest.release")
    probe(":w:1.+")
    probe("com.example::1.+")
    probe("com.example:x:")
    probe("com.example:y:1.0@+")
    "probe"("com.example:z:4.+")
    add("probe", "com.example:add:4.+")
    constraints {
        add("probe", "com.example:con:5.+")
    }
    // annotation processors
    probeImplementation("com.google.dagger:dagger-compiler:2.0")
    probeCompile("androidx.databinding:databinding-compiler:3.0")
    probeApi("com.github.bumptech.glide:compiler:4.0")
    probeCompileOnly("com.google.auto.service:auto-service:1.0")
    probe("com.google.dagger:dagger-compiler:2.0")
    probeAnnotationProcessor("com.google.dagger:dagger-compiler:2.0")
    probeImplementation("com.google.dagger:dagger-compiler")
    probeImplementation("com.google.dagger:dagger-compiler:$dep")
    probeImplementation(platform("com.google.dagger:dagger-compiler:2.1"))
    probeImplementation("com.google.dagger:dagger-compiler:2.2@jar")
    probeImplementation("com.google.dagger:dagger-compiler:2.+")
    // paths
    probe(files("/abs/path.jar"))
    probe(files("libs/ok.jar"))
    probe(files("C:\\libs\\x.jar"))
    probe(files("libs\\y.jar"))
    probe(files("/a.jar", "b.jar"))
    probe(files( "/space.jar" ))
    probe(files("C:/x.jar"))
    probe(fileTree("/tree"))
}
