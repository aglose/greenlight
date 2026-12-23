#!/bin/sh
# Writes the classpath list `tests/lint_types.rs` needs (GREENLIGHT_TEST_LINT_CLASSPATH):
# Android SDK platform 35's android.jar (with data/ beside it), kotlin-stdlib-2.4.21.jar and
# kotlinx-coroutines-core-jvm-1.9.0.jar (from classpath.sh), and the checksummed annotation jars
# and AndroidX / Compose libraries listed in lint-classpath.sha256 (an .aar is read as its
# classes.jar), and UAST with the IntelliJ core for the checks of lint checks.
#
#   tools/ci/lint-classpath.sh [-o LISTFILE]   prints the list file's path on its last line
set -eu

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
dir=${GREENLIGHT_CI_JARS:-$root/target/ci-libs}
sums=${GREENLIGHT_CI_LINT_SUMS:-$here/lint-classpath.sha256}
sdk=${COMPILE_SDK:-35}
list=$dir/lint-classpath.txt
while getopts o: opt; do
  case $opt in
    o) list=$OPTARG ;;
    *) echo "usage: $0 [-o LISTFILE]" >&2; exit 2 ;;
  esac
done

say() { echo "lint-classpath.sh: $*" >&2; }
die() { say "$*"; exit 1; }

sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1" | cut -d' ' -f1
  else shasum -a 256 "$1" | cut -d' ' -f1; fi
}

wanted() {
  w=$(awk -v f="$1" '$2 == f { print $1 }' "$sums")
  [ -n "$w" ] || die "no checksum for $1 in $sums"
  echo "$w"
}

fetch() {
  repo=$1
  group=$2
  artifact=$3
  version=$4
  file=$artifact-$version.${5:-jar}
  want=$(wanted "$file")
  path=$dir/$file
  if [ -f "$path" ] && [ "$(sha256_of "$path")" = "$want" ]; then
    say "$file: present, checksum ok"
    return
  fi
  rm -f "$path"
  url=$repo/$(echo "$group" | tr . /)/$artifact/$version/$file
  say "$file: fetching $url"
  mkdir -p "$dir"
  tmp=$path.part.$$
  curl --fail --silent --show-error --location --retry 3 --retry-delay 2 --output "$tmp" "$url" \
    || { rm -f "$tmp"; die "$file: download from $url failed"; }
  got=$(sha256_of "$tmp")
  if [ "$got" != "$want" ]; then
    rm -f "$tmp"
    die "$file: CHECKSUM MISMATCH, expected $want, got $got"
  fi
  mv "$tmp" "$path"
  say "$file: checksum ok"
}

# Ensure kotlin-stdlib-2.4.21.jar and kotlinx-coroutines-core-jvm-1.9.0.jar are present via
# classpath.sh.
if [ ! -f "$dir/kotlin-stdlib-2.4.21.jar" ] || [ ! -f "$dir/kotlinx-coroutines-core-jvm-1.9.0.jar" ]; then
  "$here/classpath.sh" >/dev/null
fi

gmaven=https://dl.google.com/dl/android/maven2
mcentral=${MAVEN_REPO:-https://repo.maven.apache.org/maven2}

fetch "$gmaven" androidx.annotation annotation-jvm 1.9.1
fetch "$gmaven" androidx.annotation annotation-experimental 1.5.1 aar
fetch "$mcentral" com.google.errorprone error_prone_annotations 2.36.0
fetch "$mcentral" org.jetbrains annotations 26.0.1
fetch "$mcentral" org.jspecify jspecify 1.0.0
fetch "$mcentral" com.google.guava listenablefuture 1.0
fetch "$mcentral" io.reactivex.rxjava2 rxjava 2.2.9
fetch "$mcentral" org.jetbrains.kotlinx kotlinx-serialization-core-jvm 1.7.3
fetch "$gmaven" androidx.collection collection-jvm 1.6.0
fetch "$gmaven" androidx.arch.core core-common 2.2.0
fetch "$gmaven" androidx.core core 1.19.1 aar
fetch "$gmaven" androidx.savedstate savedstate-android 1.4.0 aar
fetch "$gmaven" androidx.navigationevent navigationevent-android 1.0.0 aar
fetch "$gmaven" androidx.startup startup-runtime 1.2.0 aar
fetch "$gmaven" androidx.lifecycle lifecycle-common-jvm 2.11.0
fetch "$gmaven" androidx.lifecycle lifecycle-livedata-core 2.11.0 aar
fetch "$gmaven" androidx.lifecycle lifecycle-runtime-android 2.11.0 aar
fetch "$gmaven" androidx.lifecycle lifecycle-viewmodel-android 2.11.0 aar
fetch "$gmaven" androidx.lifecycle lifecycle-viewmodel-savedstate-android 2.11.0 aar
fetch "$gmaven" androidx.lifecycle lifecycle-runtime-compose-android 2.11.0 aar
fetch "$gmaven" androidx.lifecycle lifecycle-viewmodel-compose-android 2.11.0 aar
fetch "$gmaven" androidx.activity activity 1.13.0 aar
fetch "$gmaven" androidx.activity activity-compose 1.13.0 aar
fetch "$gmaven" androidx.fragment fragment 1.9.1 aar
fetch "$gmaven" androidx.appcompat appcompat 1.7.1 aar
fetch "$gmaven" androidx.navigation navigation-common-android 2.9.6 aar
fetch "$gmaven" androidx.navigation navigation-runtime-android 2.9.6 aar
fetch "$gmaven" androidx.work work-runtime 2.12.0 aar
fetch "$gmaven" androidx.work work-rxjava2 2.12.0 aar
fetch "$gmaven" androidx.recyclerview recyclerview 1.4.0 aar
fetch "$gmaven" androidx.test.uiautomator uiautomator 2.4.1 aar
fetch "$gmaven" androidx.compose.runtime runtime-android 1.13.0 aar
fetch "$gmaven" androidx.compose.runtime runtime-annotation-android 1.13.0 aar
fetch "$gmaven" androidx.compose.runtime runtime-saveable-android 1.13.0 aar
fetch "$gmaven" androidx.compose.runtime runtime-retain-android 1.13.0 aar
fetch "$gmaven" androidx.compose.ui ui-unit-android 1.13.0 aar
fetch "$gmaven" androidx.compose.ui ui-geometry-android 1.13.0 aar
fetch "$gmaven" androidx.compose.ui ui-graphics-android 1.13.0 aar
fetch "$gmaven" androidx.compose.ui ui-text-android 1.13.0 aar
fetch "$gmaven" androidx.compose.ui ui-android 1.13.0 aar
fetch "$gmaven" androidx.compose.animation animation-core-android 1.13.0 aar
fetch "$gmaven" androidx.compose.animation animation-android 1.13.0 aar
fetch "$gmaven" androidx.compose.foundation foundation-layout-android 1.13.0 aar
fetch "$gmaven" androidx.compose.foundation foundation-android 1.13.0 aar
fetch "$gmaven" androidx.compose.material material-android 1.12.1 aar
fetch "$gmaven" androidx.compose.material3 material3-android 1.5.0 aar
fetch "$gmaven" androidx.media3 media3-common 1.11.0 aar
fetch "$gmaven" androidx.media3 media3-exoplayer 1.11.0 aar
fetch "$gmaven" androidx.media3 media3-exoplayer-hls 1.11.0 aar
fetch "$gmaven" androidx.media3 media3-extractor 1.11.0 aar
fetch "$gmaven" androidx.media3 media3-container 1.11.0 aar
fetch "$gmaven" androidx.media3 media3-decoder 1.11.0 aar
fetch "$gmaven" androidx.media3 media3-datasource 1.11.0 aar
fetch "$gmaven" androidx.media3 media3-database 1.11.0 aar
# The libraries whose own lint.jar checks the lint-types fixtures of navigation-compose,
# constraintlayout-compose, protolayout, credentials, lifecycle-runtime-testing, annotation-keep,
# glance-wear and remote-compose were recorded with, and what their API is made of.
fetch "$gmaven" androidx.navigation navigation-compose-android 2.10.2 aar
fetch "$gmaven" androidx.constraintlayout constraintlayout-compose-android 1.1.2 aar
fetch "$gmaven" androidx.constraintlayout constraintlayout-core 1.1.2
fetch "$gmaven" androidx.wear.protolayout protolayout-expression 1.4.2 aar
fetch "$gmaven" androidx.wear.protolayout protolayout 1.4.2 aar
fetch "$gmaven" androidx.wear.protolayout protolayout-material 1.4.2 aar
fetch "$gmaven" androidx.wear.protolayout protolayout-material3 1.4.2 aar
fetch "$gmaven" androidx.credentials credentials 1.7.0-alpha03 aar
fetch "$gmaven" androidx.lifecycle lifecycle-runtime-testing-android 2.11.1 aar
fetch "$mcentral" org.jetbrains.kotlinx kotlinx-coroutines-test-jvm 1.9.0
fetch "$gmaven" androidx.annotation.keep keep-android 1.0.0-alpha01 aar
fetch "$gmaven" androidx.glance.wear wear-core 1.0.0-alpha25 aar
fetch "$gmaven" androidx.glance.wear wear 1.0.0-alpha25 aar
fetch "$gmaven" androidx.compose.remote remote-creation-compose-android 1.0.0-alpha26 aar
fetch "$gmaven" androidx.compose.remote remote-creation-android 1.0.0-alpha26 aar
fetch "$gmaven" androidx.compose.remote remote-creation-core 1.0.0-alpha26
fetch "$gmaven" androidx.compose.remote remote-core 1.0.0-alpha26
fetch "$gmaven" androidx.compose.remote remote-creation-expression 1.0.0-alpha26
fetch "$gmaven" androidx.lifecycle lifecycle-service 2.11.0 aar
fetch "$gmaven" androidx.wear.compose.remote remote-material3 1.0.0-alpha18 aar
fetch "$gmaven" androidx.wear.compose compose-material3 1.5.5 aar
fetch "$gmaven" androidx.compose.ui ui-util-android 1.13.0 aar
# InstantAppCall: 18.2.0 deprecates the method, so lint reports only the versions before it.
fetch "$gmaven" com.google.android.gms play-services-instantapps 18.1.0 aar
fetch "$gmaven" com.google.android.gms play-services-instantapps 18.2.0 aar
# Coil: its check ships in coil-core's lint.jar, and coil has ImageView.load.
fetch "$mcentral" io.coil-kt.coil3 coil-core-android 3.7.0 aar
fetch "$mcentral" io.coil-kt.coil3 coil-android 3.7.0 aar
# UAST and the IntelliJ core lint-api 32.6.0-alpha02 compiles against: what UElementAsPsi checks.
fetch "$gmaven" com.android.tools.external.org-jetbrains uast 32.6.0-alpha02
fetch "$gmaven" com.android.tools.external.com-intellij intellij-core 32.6.0-alpha02

android_home=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}
if [ -z "$android_home" ] && [ -d /usr/local/lib/android/sdk ]; then
  android_home=/usr/local/lib/android/sdk
fi
[ -n "$android_home" ] || die "no ANDROID_HOME / ANDROID_SDK_ROOT set"
android_jar="$android_home/platforms/android-$sdk/android.jar"
[ -f "$android_jar" ] || die "$android_jar does not exist (install platforms;android-$sdk)"

mkdir -p "$(dirname "$list")"
{
  echo "$android_jar"
  echo "$dir/kotlin-stdlib-2.4.21.jar"
  echo "$dir/annotation-jvm-1.9.1.jar"
  echo "$dir/annotation-experimental-1.5.1.aar"
  echo "$dir/error_prone_annotations-2.36.0.jar"
  echo "$dir/annotations-26.0.1.jar"
  echo "$dir/jspecify-1.0.0.jar"
  echo "$dir/listenablefuture-1.0.jar"
  echo "$dir/rxjava-2.2.9.jar"
  echo "$dir/kotlinx-coroutines-core-jvm-1.9.0.jar"
  echo "$dir/kotlinx-serialization-core-jvm-1.7.3.jar"
  echo "$dir/collection-jvm-1.6.0.jar"
  echo "$dir/core-common-2.2.0.jar"
  echo "$dir/core-1.19.1.aar"
  echo "$dir/savedstate-android-1.4.0.aar"
  echo "$dir/navigationevent-android-1.0.0.aar"
  echo "$dir/startup-runtime-1.2.0.aar"
  echo "$dir/lifecycle-common-jvm-2.11.0.jar"
  echo "$dir/lifecycle-livedata-core-2.11.0.aar"
  echo "$dir/lifecycle-runtime-android-2.11.0.aar"
  echo "$dir/lifecycle-viewmodel-android-2.11.0.aar"
  echo "$dir/lifecycle-viewmodel-savedstate-android-2.11.0.aar"
  echo "$dir/lifecycle-runtime-compose-android-2.11.0.aar"
  echo "$dir/lifecycle-viewmodel-compose-android-2.11.0.aar"
  echo "$dir/activity-1.13.0.aar"
  echo "$dir/activity-compose-1.13.0.aar"
  echo "$dir/fragment-1.9.1.aar"
  echo "$dir/appcompat-1.7.1.aar"
  echo "$dir/navigation-common-android-2.9.6.aar"
  echo "$dir/navigation-runtime-android-2.9.6.aar"
  echo "$dir/work-runtime-2.12.0.aar"
  echo "$dir/work-rxjava2-2.12.0.aar"
  echo "$dir/recyclerview-1.4.0.aar"
  echo "$dir/uiautomator-2.4.1.aar"
  echo "$dir/runtime-android-1.13.0.aar"
  echo "$dir/runtime-annotation-android-1.13.0.aar"
  echo "$dir/runtime-saveable-android-1.13.0.aar"
  echo "$dir/runtime-retain-android-1.13.0.aar"
  echo "$dir/ui-unit-android-1.13.0.aar"
  echo "$dir/ui-geometry-android-1.13.0.aar"
  echo "$dir/ui-graphics-android-1.13.0.aar"
  echo "$dir/ui-text-android-1.13.0.aar"
  echo "$dir/ui-android-1.13.0.aar"
  echo "$dir/animation-core-android-1.13.0.aar"
  echo "$dir/animation-android-1.13.0.aar"
  echo "$dir/foundation-layout-android-1.13.0.aar"
  echo "$dir/foundation-android-1.13.0.aar"
  echo "$dir/material-android-1.12.1.aar"
  echo "$dir/material3-android-1.5.0.aar"
  echo "$dir/media3-common-1.11.0.aar"
  echo "$dir/media3-exoplayer-1.11.0.aar"
  echo "$dir/media3-exoplayer-hls-1.11.0.aar"
  echo "$dir/media3-extractor-1.11.0.aar"
  echo "$dir/media3-container-1.11.0.aar"
  echo "$dir/media3-decoder-1.11.0.aar"
  echo "$dir/media3-datasource-1.11.0.aar"
  echo "$dir/media3-database-1.11.0.aar"
  echo "$dir/navigation-compose-android-2.10.2.aar"
  echo "$dir/constraintlayout-compose-android-1.1.2.aar"
  echo "$dir/constraintlayout-core-1.1.2.jar"
  echo "$dir/protolayout-expression-1.4.2.aar"
  echo "$dir/protolayout-1.4.2.aar"
  echo "$dir/protolayout-material-1.4.2.aar"
  echo "$dir/protolayout-material3-1.4.2.aar"
  echo "$dir/credentials-1.7.0-alpha03.aar"
  echo "$dir/lifecycle-runtime-testing-android-2.11.1.aar"
  echo "$dir/kotlinx-coroutines-test-jvm-1.9.0.jar"
  echo "$dir/keep-android-1.0.0-alpha01.aar"
  echo "$dir/wear-core-1.0.0-alpha25.aar"
  echo "$dir/wear-1.0.0-alpha25.aar"
  echo "$dir/remote-creation-compose-android-1.0.0-alpha26.aar"
  echo "$dir/remote-creation-android-1.0.0-alpha26.aar"
  echo "$dir/remote-creation-core-1.0.0-alpha26.jar"
  echo "$dir/remote-core-1.0.0-alpha26.jar"
  echo "$dir/remote-creation-expression-1.0.0-alpha26.jar"
  echo "$dir/lifecycle-service-2.11.0.aar"
  echo "$dir/remote-material3-1.0.0-alpha18.aar"
  echo "$dir/compose-material3-1.5.5.aar"
  echo "$dir/ui-util-android-1.13.0.aar"
  echo "$dir/play-services-instantapps-18.1.0.aar"
  echo "$dir/play-services-instantapps-18.2.0.aar"
  echo "$dir/coil-core-android-3.7.0.aar"
  echo "$dir/coil-android-3.7.0.aar"
  echo "$dir/uast-32.6.0-alpha02.jar"
  echo "$dir/intellij-core-32.6.0-alpha02.jar"
} > "$list"
say "wrote $list"
echo "$list"
