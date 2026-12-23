<#
Makes an app with the benchmark, for Android 8 or newer, on phones and
Chromebooks:

    powershell -ExecutionPolicy Bypass -File tools/harness/package_android.ps1

The .apk goes to ../understory-builds, outside the repository. Commit first, as
for package_benchmark.ps1, or add -AllowUncommitted. Needs Android Studio, its
NDK, and `rustup target add aarch64-linux-android x86_64-linux-android`.
-Check only looks for mistakes in the Rust code, for both kinds of processor.

The app is signed with this PC's debug key, the one Android Studio makes too.
That is enough for testing, but not for a shop.
#>
param(
    [string]$Output = "$PSScriptRoot/../../../understory-builds",
    [switch]$AllowUncommitted,
    [switch]$Check
)
$ErrorActionPreference = "Stop"
$root = (Resolve-Path "$PSScriptRoot/../..").Path
$oldest = 26

function Assert-Ran($What) { if ($LASTEXITCODE) { throw "$What failed" } }
function Get-Newest($Folder) {
    $found = Get-ChildItem $Folder -Directory | Sort-Object { [version]($_.Name -replace "[^\d.]", "" -replace "^(\d+)$", '$1.0') }
    if (!$found) { throw "nothing in $Folder" }
    $found[-1].FullName
}
$sdk = if ($env:ANDROID_HOME) { $env:ANDROID_HOME } else { "$env:LOCALAPPDATA\Android\Sdk" }
$clang = "$(Get-Newest "$sdk\ndk")\toolchains\llvm\prebuilt\windows-x86_64\bin"
$buildTools = Get-Newest "$sdk\build-tools"
$androidJar = "$(Get-Newest "$sdk\platforms")\android.jar"
$java = "$env:ProgramFiles\Android\Android Studio\jbr"

$changes = git -C $root status --porcelain
Assert-Ran "git"
if ($changes -and !$AllowUncommitted -and !$Check) { throw "There are uncommitted changes. Commit them first." }
$commit = git -C $root rev-parse --short=12 HEAD
$name = "understory-benchmark-android-$commit"
if ($changes) { $name += "-uncommitted" }

# Android's name for each kind of processor, and Rust's.
$processors = [ordered]@{ "arm64-v8a" = "aarch64-linux-android"; "x86_64" = "x86_64-linux-android" }
$target = "$root\target\android"
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
$rustupHome = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { "$env:USERPROFILE\.rustup" }
# Keeps folder names, which contain the user's name, out of the program.
$flags = "--remap-path-prefix=$cargoHome=cargo", "--remap-path-prefix=$rustupHome=rustup",
    "--remap-path-prefix=$root=understory", "-Cstrip=symbols"

$apk = "$target\apk"
if (Test-Path $apk) { Remove-Item $apk -Recurse -Force -Confirm:$false }
$old = @{}
function Set-Variable-For-Build($Key, $Value) {
    if (!$old.ContainsKey($Key)) { $old[$Key] = [Environment]::GetEnvironmentVariable($Key) }
    [Environment]::SetEnvironmentVariable($Key, $Value)
}
try {
    Set-Variable-For-Build "CARGO_ENCODED_RUSTFLAGS" ($flags -join [char]0x1F)
    Set-Variable-For-Build "JAVA_HOME" $java
    foreach ($abi in $processors.Keys) {
        $rust = $processors[$abi]
        $under = $rust -replace "-", "_"
        $linker = "$clang\$rust$oldest-clang.cmd"
        Set-Variable-For-Build "CARGO_TARGET_$($under.ToUpper())_LINKER" $linker
        Set-Variable-For-Build "CC_$under" $linker
        Set-Variable-For-Build "AR_$under" "$clang\llvm-ar.exe"
        Set-Variable-For-Build "CFLAGS_$under" "-ffile-prefix-map=$cargoHome=cargo"
        $common = "-p", "game", "--lib", "--locked", "--target", $rust, "--target-dir", $target,
            "--manifest-path", "$root\Cargo.toml"
        if ($Check) {
            cargo clippy @common "--" -D warnings
            Assert-Ran "the check for $abi"
            continue
        }
        cargo rustc --release @common --crate-type cdylib
        Assert-Ran "the build for $abi"
        [void](New-Item -ItemType Directory -Force "$apk\lib\$abi")
        Copy-Item "$target\$rust\release\libgame.so" "$apk\lib\$abi\libunderstory.so"
    }
    if ($Check) { return }

    foreach ($file in Get-ChildItem "$apk\lib" -Recurse -File) {
        $contents = [Text.Encoding]::GetEncoding("iso-8859-1").GetString([IO.File]::ReadAllBytes($file.FullName))
        if ($contents -match ("(?i)users[\\/]" + [regex]::Escape($env:USERNAME))) {
            throw "the program contains a folder name with the user's name in it"
        }
    }

    [void](New-Item -ItemType Directory -Force "$apk\classes")
    & "$java\bin\javac.exe" -nowarn -Xlint:-options -source 8 -target 8 -bootclasspath "$androidJar;$buildTools\core-lambda-stubs.jar" `
        -d "$apk\classes" (Get-ChildItem "$PSScriptRoot\android\*.java").FullName
    Assert-Ran "javac"
    $classes = (Get-ChildItem "$apk\classes" -Recurse -Filter *.class).FullName
    & "$java\bin\java.exe" -cp "$buildTools\lib\d8.jar" com.android.tools.r8.D8 --release `
        --min-api $oldest --lib $androidJar --output $apk $classes
    Assert-Ran "d8"

    & "$buildTools\aapt2.exe" link -o "$apk\unsigned.apk" -I $androidJar `
        --manifest "$PSScriptRoot\android\AndroidManifest.xml" --min-sdk-version $oldest `
        --target-sdk-version 33 --version-code 1 --version-name $commit
    Assert-Ran "aapt2"
    # Not Compress-Archive: Android needs / in the names, and that writes \.
    Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
    $zip = [IO.Compression.ZipFile]::Open("$apk\unsigned.apk", "Update")
    try {
        $files = @("classes.dex") + ($processors.Keys | ForEach-Object { "lib/$_/libunderstory.so" })
        foreach ($file in $files) {
            [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, "$apk\$file", $file)
        }
    }
    finally { $zip.Dispose() }
    & "$buildTools\zipalign.exe" -f 4 "$apk\unsigned.apk" "$apk\aligned.apk"
    Assert-Ran "zipalign"

    $key = "$env:USERPROFILE\.android\debug.keystore"
    if (!(Test-Path $key)) {
        & "$java\bin\keytool.exe" -genkeypair -keystore $key -storepass android -keypass android `
            -alias androiddebugkey -keyalg RSA -keysize 2048 -validity 10000 `
            -dname "CN=Android Debug,O=Android,C=US"
        Assert-Ran "keytool"
    }
    [void](New-Item -ItemType Directory -Force $Output)
    $result = Join-Path (Resolve-Path $Output).Path "$name.apk"
    & "$java\bin\java.exe" -jar "$buildTools\lib\apksigner.jar" sign --ks $key `
        --ks-pass pass:android --v4-signing-enabled false --out $result "$apk\aligned.apk"
    Assert-Ran "apksigner"
    Write-Output "Made $result ($([math]::Round((Get-Item $result).Length / 1MB, 1)) MB)"
}
finally {
    foreach ($key in $old.Keys) { [Environment]::SetEnvironmentVariable($key, $old[$key]) }
}
