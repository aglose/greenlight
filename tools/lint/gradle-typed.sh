#!/usr/bin/env bash
# Refresh the library-dependent fixtures that need AGP's lint model. Keep the
# original source paths in the oracle even when AGP needs a different source set.
set -euo pipefail
cd "$(dirname "$0")/../../tests/fixtures/lint-types"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
work=$(cd "$work" && pwd -P)
cat > "$work/settings.gradle.kts" <<'KTS'
pluginManagement { repositories { google(); mavenCentral(); gradlePluginPortal() } }
dependencyResolutionManagement { repositories { google(); mavenCentral() } }
rootProject.name = "checkprobes"
include(":nio", ":compat", ":compatxml")
KTS
echo 'plugins { id("com.android.application") version "9.6.0-alpha08" apply false }' > "$work/build.gradle.kts"
echo 'android.useAndroidX=true' > "$work/gradle.properties"
for module in nio compat compatxml; do
    dir="$work/$module"
    mkdir -p "$dir/src/main/kotlin"
    echo '<manifest xmlns:android="http://schemas.android.com/apk/res/android"><application /></manifest>' > "$dir/src/main/AndroidManifest.xml"
    if [[ $module == nio ]]; then
        cp -R api/nio_desugaring/src/main/kotlin/test "$dir/src/main/kotlin/"
        min=21
        issue=NioDesugaring
    else
        fixture=appcompat_method/basic
        if [[ $module == compatxml ]]; then
            fixture=appcompat_method/lint_xml
            cp "$fixture/lint.xml" "$dir/"
        fi
        cp -R "$fixture/src/test" "$dir/src/main/kotlin/"
        min=24
        issue=AppCompatMethod
    fi
    cat > "$dir/build.gradle.kts" <<KTS
plugins { id("com.android.application") }
android {
    namespace = "test.pkg"
    compileSdk = 35
    defaultConfig { minSdk = $min; targetSdk = 35 }
    lint { abortOnError = false; xmlReport = true; htmlReport = false; checkOnly += "$issue" }
}
KTS
    if [[ $module == nio ]]; then
        echo 'android.compileOptions.isCoreLibraryDesugaringEnabled = true' >> "$dir/build.gradle.kts"
        echo 'dependencies { coreLibraryDesugaring("com.android.tools:desugar_jdk_libs_nio:2.1.4") }' >> "$dir/build.gradle.kts"
    else
        echo 'dependencies { implementation("androidx.appcompat:appcompat:1.7.1"); implementation("androidx.activity:activity:1.10.1") }' >> "$dir/build.gradle.kts"
    fi
done
(cd "$work" && "${GRADLE:-gradle}" --max-workers=2 lintDebug)
copy_report() {
    local module=$1 fixture=$2
    local report="$work/$module/build/reports/lint-results-debug.xml"
    grep -q '<issue$' "$report"
    ! grep -q 'id="LintError"' "$report" || exit 1
    sed "s|file=\"$work/$module/$3|file=\"$4|g" "$report" > "$work/$module.xml"
    ! grep -qF "$work" "$work/$module.xml" || exit 1
    cp "$work/$module.xml" "$fixture/expected.xml"
}
copy_report nio api/nio_desugaring '' ''
copy_report compat appcompat_method/basic src/main/kotlin/ src/
copy_report compatxml appcompat_method/lint_xml src/main/kotlin/ src/
