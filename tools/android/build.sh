#!/usr/bin/env bash
# Builds the Android app with the Android SDK's own tools (no Gradle).
#
#   tools/android/build.sh <target> <profile> <out.apk>
#   tools/android/build.sh aarch64-linux-android release fallout_2d20.apk
#
# Needs ANDROID_HOME with a platform, build-tools and an NDK, a JDK, and
# `rustup target add <target>`. Signed with ANDROID_KEYSTORE (a .p12 file) and
# ANDROID_KEYSTORE_PASSWORD when they're set, or else with a throwaway key.
set -euo pipefail

target=${1:?target}
profile=${2:?profile}
out=$(realpath -m "${3:?out.apk}")
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
min_sdk=26
target_sdk=35

newest() { ls -d "$1"/* 2>/dev/null | sort -V | tail -1; }
sdk=${ANDROID_HOME:?set ANDROID_HOME}
tools=$(newest "$sdk/build-tools")
ndk=${ANDROID_NDK_HOME:-$(newest "$sdk/ndk")}
jar=$(for v in 35 36 37; do f=$sdk/platforms/android-$v/android.jar; [ -f "$f" ] && echo "$f" && break; done || true)
[ -n "$jar" ] || { echo "no Android platform 35 or later in $sdk" >&2; exit 1; }
bin=$(ls -d "$ndk"/toolchains/llvm/prebuilt/*/bin | head -1)
echo "build-tools $tools, ndk $ndk, $jar"

case $target in
    aarch64-linux-android) abi=arm64-v8a ;;
    x86_64-linux-android) abi=x86_64 ;;
    *) echo "unknown target $target" >&2; exit 1 ;;
esac

# --- the Rust library
env_name=$(echo "$target" | tr a-z- A-Z_)
export "CARGO_TARGET_${env_name}_LINKER=$bin/$target$min_sdk-clang"
export "CC_${target//-/_}=$bin/$target$min_sdk-clang"
export "AR_${target//-/_}=$bin/llvm-ar"
# newer phones load libraries in 16 KB pages
export "CARGO_TARGET_${env_name}_RUSTFLAGS=-C link-arg=-Wl,-z,max-page-size=16384"
cd "$root"
cargo rustc --locked -p fallout_app --lib --target "$target" --profile "$profile" --crate-type cdylib
dir=$profile
[ "$profile" = dev ] && dir=debug

work=$root/target/android/$abi
rm -rf "$work"
mkdir -p "$work/lib/$abi" "$work/classes" "$work/res/drawable-nodpi"
strip=--strip-all
# keep the names, for reading a stack
[ "$profile" = dev ] && strip=--strip-debug
"$bin/llvm-strip" $strip -o "$work/lib/$abi/libfallout_2d20.so" "target/$target/$dir/libfallout_app.so"

# --- the Java side and the package
version=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/app/Cargo.toml | head -1)
IFS=. read -r major minor patch <<<"$version"
code=$((major * 10000 + minor * 100 + patch))
cp crates/app/assets/icon.png "$work/res/drawable-nodpi/icon.png"
"$tools/aapt2" compile --dir "$work/res" -o "$work/res.zip"
"$tools/aapt2" link -o "$work/app.apk" -I "$jar" --manifest "$here/AndroidManifest.xml" \
    --min-sdk-version $min_sdk --target-sdk-version $target_sdk \
    --version-code "$code" --version-name "$version" "$work/res.zip"
javac -Xlint:-options -source 8 -target 8 -classpath "$jar" -d "$work/classes" $(find "$here/java" -name '*.java')
"$tools/d8" --release --lib "$jar" --min-api $min_sdk --output "$work" $(find "$work/classes" -name '*.class')
(cd "$work" && zip -q app.apk classes.dex && zip -q -0 app.apk "lib/$abi/libfallout_2d20.so")
"$tools/zipalign" -f -P 16 4 "$work/app.apk" "$work/aligned.apk"

# --- sign it
if [ -n "${ANDROID_KEYSTORE:-}" ]; then
    store=$ANDROID_KEYSTORE
    export KEY_PASSWORD=${ANDROID_KEYSTORE_PASSWORD:?set ANDROID_KEYSTORE_PASSWORD}
    # make-android-key.ps1 7.0.0 left a carriage return at the end of the key's
    # password, which nobody would type: the same key, wrapped again without it
    export KEY_PASSWORD_CR=$KEY_PASSWORD$'\r'
    if ! openssl pkcs12 -in "$store" -passin env:KEY_PASSWORD -noout 2>/dev/null &&
        openssl pkcs12 -in "$store" -passin env:KEY_PASSWORD_CR -noout 2>/dev/null; then
        (umask 077 && openssl pkcs12 -in "$store" -passin env:KEY_PASSWORD_CR -nodes -out "$work/key.pem" 2>/dev/null &&
            openssl pkcs12 -export -name app -in "$work/key.pem" -out "$work/key.p12" -passout env:KEY_PASSWORD)
        rm -f "$work/key.pem"
        store=$work/key.p12
    fi
else
    echo "no ANDROID_KEYSTORE: signing with a throwaway key"
    store=$work/throwaway.p12
    export KEY_PASSWORD=throwaway
    keytool -genkeypair -storetype PKCS12 -keystore "$store" -storepass "$KEY_PASSWORD" -alias app \
        -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=fallout_2d20 test"
fi
"$tools/apksigner" sign --ks "$store" --ks-type PKCS12 --ks-pass env:KEY_PASSWORD --out "$out" "$work/aligned.apk"
rm -f "$work/key.p12"
"$tools/apksigner" verify --print-certs "$out" | head -3
ls -l "$out"
