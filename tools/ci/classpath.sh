#!/bin/sh
# Writes the classpath list the type fixtures need (GREENLIGHT_TEST_CLASSPATH): the Kotlin standard
# library, the JDK's java.base.jmod and kotlinx-coroutines, the three the fixtures were recorded
# with. The two jars come from Maven Central at the versions in classpath.sha256 and are checked
# against the SHA-256 sums there; a jar that does not match is never used, and the script stops.
# java.base.jmod is the one of the JDK in JAVA_HOME (CI: actions/setup-java, Temurin 21.0.6+7;
# the fixtures were recorded with that JDK), else of the `java` on the PATH.
#
#   tools/ci/classpath.sh [-o LISTFILE]      prints the list file's path on its last line
#
# Environment:
#   GREENLIGHT_CI_JARS  where the jars are kept (default: target/ci-libs in the checkout). A jar
#                      already there with the right sum is not fetched again.
#   GREENLIGHT_CI_SUMS  the sums file (default: classpath.sha256 beside this script).
#   GREENLIGHT_CI_JMOD  a java.base.jmod to use in place of a JDK's (CI keeps the one it needs).
#   MAVEN_REPO         the repository (default: https://repo.maven.apache.org/maven2).
set -eu

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
dir=${GREENLIGHT_CI_JARS:-$root/target/ci-libs}
sums=${GREENLIGHT_CI_SUMS:-$here/classpath.sha256}
repo=${MAVEN_REPO:-https://repo.maven.apache.org/maven2}
list=$dir/classpath.txt
while getopts o: opt; do
  case $opt in
    o) list=$OPTARG ;;
    *) echo "usage: $0 [-o LISTFILE]" >&2; exit 2 ;;
  esac
done

say() { echo "classpath.sh: $*" >&2; }
die() { say "$*"; exit 1; }

sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1" | cut -d' ' -f1
  else shasum -a 256 "$1" | cut -d' ' -f1; fi
}

# The sum committed for a file name; fails if there is none.
wanted() {
  w=$(awk -v f="$1" '$2 == f { print $1 }' "$sums")
  [ -n "$w" ] || die "no checksum for $1 in $sums"
  echo "$w"
}

# fetch GROUP ARTIFACT VERSION: leaves $dir/ARTIFACT-VERSION.jar with the committed sum, or fails.
# Maven Central's layout: <repo>/<group with / for .>/<artifact>/<version>/<artifact>-<version>.jar
fetch() {
  file=$2-$3.jar
  want=$(wanted "$file")
  path=$dir/$file
  if [ -f "$path" ] && [ "$(sha256_of "$path")" = "$want" ]; then
    say "$file: present, checksum ok"
    return
  fi
  if [ -f "$path" ]; then
    say "$file: present but its checksum differs, removing it and fetching it again"
    rm -f "$path"
  fi
  url=$repo/$(echo "$1" | tr . /)/$2/$3/$file
  say "$file: fetching $url"
  mkdir -p "$dir"
  tmp=$path.part.$$
  curl --fail --silent --show-error --location --retry 3 --retry-delay 2 --output "$tmp" "$url" \
    || { rm -f "$tmp"; die "$file: the download from $url failed"; }
  got=$(sha256_of "$tmp")
  if [ "$got" != "$want" ]; then
    rm -f "$tmp"
    die "$file: CHECKSUM MISMATCH, expected $want, got $got (from $url)"
  fi
  mv "$tmp" "$path"
  say "$file: checksum ok"
}

fetch org.jetbrains.kotlin kotlin-stdlib 2.4.21
fetch org.jetbrains.kotlinx kotlinx-coroutines-core-jvm 1.9.0

# The JDK.
if [ -n "${GREENLIGHT_CI_JMOD:-}" ]; then
  jmod=$GREENLIGHT_CI_JMOD
  [ -f "$jmod" ] || die "GREENLIGHT_CI_JMOD: $jmod does not exist"
else
  if [ -n "${JAVA_HOME:-}" ]; then
    jdk=$JAVA_HOME
  elif command -v java >/dev/null 2>&1; then
    jdk=$(java -XshowSettings:properties -version 2>&1 | sed -n 's/^ *java\.home = //p')
  else
    die "no JDK: set JAVA_HOME (java.base.jmod is read from \$JAVA_HOME/jmods)"
  fi
  jmod=$jdk/jmods/java.base.jmod
  [ -f "$jmod" ] || die "$jmod does not exist: JAVA_HOME must be a full JDK, not a JRE"
fi
say "java.base.jmod: $jmod"

mkdir -p "$(dirname "$list")"
{
  echo "$dir/kotlin-stdlib-2.4.21.jar"
  echo "$jmod"
  echo "$dir/kotlinx-coroutines-core-jvm-1.9.0.jar"
} > "$list"
say "wrote $list"
echo "$list"
