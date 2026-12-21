#!/bin/sh
# Records special.ssml from special.xml with Greta's own Speech class: JDK 8 in JAVA_HOME and the compiled jars
# (ant -f build-all.xml). Never edit special.ssml by hand.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../../../../../.." && pwd)
java_home=${JAVA_HOME:?set JAVA_HOME to a JDK 8}
jar="$repo/bin/Common/Lib/Internal/Util.jar"
classes=$(mktemp -d)
trap 'rm -rf "$classes"' EXIT
"$java_home/bin/javac" -cp "$jar" -d "$classes" "$here/SsmlProbe.java"
cd "$repo/bin" # Greta.ini is read from the working directory
"$java_home/bin/java" -cp "$classes:$jar" SsmlProbe "$here/special.xml" "$here/special.ssml"
