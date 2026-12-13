plugins {
    alias(libs.plugins.android.library)
}

android {
    namespace = "com.example.comments"
    compileSdk = 35
}

dependencies {
    /* before the call */ implementation(libs.example.images)
    implementation /* between name and parenthesis */ (libs.example.images)
    implementation(/* inside, before the argument */ libs.example.images)
    implementation(libs.example.images /* inside, after the argument */)
    implementation(libs./* in the accessor */example.images)
    implementation(libs.example/* glued */.images)
    implementation(libs.example. // line comment after a dot
        images)
    implementation(libs.example.images) // trailing
    implementation(libs.example.images) /* trailing block */
    implementation(/* a string */ "com.example:images:1.0.0")
    implementation /* name */ ( /* arg */ "com.example:images:1.0.0" /* end */ )
    /*
     * A block comment
     * spanning lines
     */
    implementation(libs.example.images)
    implementation(
        // a line comment on its own line
        libs.example.images, // trailing in the arguments
    )
    implementation(/* multi
        line */ libs.example.images)
    // implementation(libs.example.images)
    /* implementation(libs.example.images) */
}
