// Soundshed Guitar's Rust Rune UI for Android: one activity (SoundshedRuneActivity) over two
// libraries. cargo builds the UI (nano-rune), and CMake the engine bridge with the app's audio
// (../CMakeLists.txt). Rune's Kotlin host is compiled from the Rune revision that Cargo.lock pins,
// so the two halves of it always match. See docs/plans/rune-android.md.

import groovy.json.JsonSlurper
import org.gradle.api.DefaultTask
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.file.FileSystemOperations
import org.gradle.api.provider.Property
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.Internal
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.TaskAction
import org.gradle.process.ExecOperations
import org.gradle.work.DisableCachingByDefault
import javax.inject.Inject

plugins {
    id("com.android.application")
}

val repoRoot: File = rootDir.resolve("../..").canonicalFile
val crateDir: File = repoRoot.resolve("nano-rune")
val minApi = 29
val ndk = "27.3.13750724"

/** Build trees outside the source tree, if asked for (gradle.properties). */
val buildRoot: File? = (project.findProperty("ssg.buildRoot") as String?)
    ?.takeIf { it.isNotBlank() }?.let { File(it) }
buildRoot?.let { layout.buildDirectory.set(it.resolve("app")) }

/** rustup's cargo, which a Gradle daemon started by an IDE may not have on its PATH. */
val cargoPath: String = File(System.getProperty("user.home"), ".cargo/bin")
    .let { bin -> listOf("cargo.exe", "cargo").map { bin.resolve(it) }.firstOrNull { it.isFile } }
    ?.absolutePath ?: "cargo"

/** Rune's Java and Kotlin, from cargo's checkout of the pinned revision. */
val runeHostSources: File = run {
    val metadata = providers.exec {
        commandLine(
            cargoPath, "metadata", "--locked", "--format-version", "1",
            "--filter-platform", "aarch64-linux-android",
            "--manifest-path", crateDir.resolve("Cargo.toml").path,
        )
    }.standardOutput.asText.get()
    @Suppress("UNCHECKED_CAST")
    val packages = (JsonSlurper().parseText(metadata) as Map<String, Any>)["packages"]
        as List<Map<String, Any>>
    val manifest = packages.first { it["name"] == "rune" }["manifest_path"] as String
    File(manifest).resolveSibling("android/src/main/java")
}

android {
    namespace = "com.soundshed.rune"
    compileSdk = 36
    ndkVersion = ndk

    defaultConfig {
        applicationId = "com.soundshed.guitar.rune"
        // As the other Android apps: API 29 has the mature AAudio path that low-latency input needs.
        minSdk = minApi
        targetSdk = 36
        versionCode = 1
        versionName = repoRoot.resolve("juce/VERSION").readText().trim()

        ndk { abiFilters += "arm64-v8a" }

        externalNativeBuild {
            cmake {
                targets += "soundshed_rune_bridge"
                arguments += "-DANDROID_STL=c++_shared"
            }
        }
    }

    externalNativeBuild {
        cmake {
            path = file("../CMakeLists.txt")
            version = "3.31.6"
            buildRoot?.let { buildStagingDirectory = it.resolve("cxx") }
        }
    }

    buildFeatures {
        // Oboe arrives as a prefab package.
        prefab = true
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            // AGP configures CMake as RelWithDebInfo (-O2) for a release variant; Release (-O3) as
            // the other Android builds do.
            externalNativeBuild {
                cmake {
                    arguments += "-DCMAKE_BUILD_TYPE=Release"
                }
            }
            // Signed with the debug key so a release build can be installed and played through: for
            // trying on a device, not for distribution.
            signingConfig = signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    sourceSets {
        getByName("main") {
            kotlin.directories.add(runeHostSources.path)
            // Java shared with the other Android apps (com.soundshed.audio).
            java.directories.add(repoRoot.resolve("android/shared/java").path)
        }
    }

    packaging {
        // Load the libraries straight out of the APK rather than unpacking a second copy.
        jniLibs.useLegacyPackaging = false
    }
}

dependencies {
    implementation("com.google.oboe:oboe:1.9.3")
}

/** Builds the UI's library with cargo, which decides for itself what is out of date. */
@DisableCachingByDefault(because = "cargo has its own cache")
abstract class CargoBuild @Inject constructor(
    private val exec: ExecOperations,
    private val fs: FileSystemOperations,
) : DefaultTask() {
    @get:Input abstract val cargo: Property<String>
    @get:Input abstract val profile: Property<String>
    @get:Input abstract val api: Property<Int>
    @get:Internal abstract val crate: DirectoryProperty
    @get:Internal abstract val toolchain: DirectoryProperty
    @get:Internal abstract val target: DirectoryProperty
    @get:OutputDirectory abstract val jniLibs: DirectoryProperty

    @TaskAction
    fun build() {
        val triple = "aarch64-linux-android"
        val exe = if (System.getProperty("os.name").startsWith("Windows")) ".exe" else ""
        val bin = toolchain.get().asFile.resolve("bin")
        // clang itself rather than the NDK's per-API wrappers, which are .cmd files on Windows.
        val clang = bin.resolve("clang$exe").path
        val clangTarget = "--target=$triple${api.get()}"
        exec.exec {
            workingDir = crate.get().asFile
            environment("CC_aarch64_linux_android", clang)
            environment("CXX_aarch64_linux_android", bin.resolve("clang++$exe").path)
            environment("AR_aarch64_linux_android", bin.resolve("llvm-ar$exe").path)
            environment("CFLAGS_aarch64_linux_android", clangTarget)
            environment("CXXFLAGS_aarch64_linux_android", clangTarget)
            environment("CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER", clang)
            // The 16 KB page size matches the bridge's (../CMakeLists.txt).
            environment(
                "CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS",
                "-C link-arg=$clangTarget -C link-arg=-Wl,-z,max-page-size=16384",
            )
            environment("CARGO_TARGET_DIR", target.get().asFile.path)
            // Without the "standalone" feature, as the library the desktop apps load is built
            // (tools/build-rune-ui.mjs).
            commandLine(
                cargo.get(), "build", "--locked", "--lib", "--no-default-features",
                "--profile", profile.get(), "--target", triple,
            )
        }
        val library = "libsoundshed_nano_rune_ui.so"
        fs.sync {
            from(target.get().asFile.resolve("$triple/${profile.get()}/$library"))
            into(jniLibs.get().dir("arm64-v8a"))
        }
    }
}

val hostTag = System.getProperty("os.name").let {
    when {
        it.startsWith("Windows") -> "windows-x86_64"
        it.startsWith("Mac") -> "darwin-x86_64"
        else -> "linux-x86_64"
    }
}

val cargoBuild = tasks.register<CargoBuild>("cargoBuild") {
    cargo.set(cargoPath)
    profile.set(providers.gradleProperty("ssg.rustProfile").orElse("release"))
    api.set(minApi)
    crate.set(crateDir)
    toolchain.set(
        androidComponents.sdkComponents.sdkDirectory.map {
            it.dir("ndk/$ndk/toolchains/llvm/prebuilt/$hostTag")
        },
    )
    target.set(buildRoot?.resolve("cargo") ?: crateDir.resolve("target"))
    outputs.upToDateWhen { false }
}

/** The UI's runtime files, as the iOS app ships them (nano-rune/ios/build.sh), under assets/ui. */
@DisableCachingByDefault(because = "A copy")
abstract class StageUiAssets @Inject constructor(private val fs: FileSystemOperations) : DefaultTask() {
    @get:Internal abstract val ui: DirectoryProperty
    @get:OutputDirectory abstract val assets: DirectoryProperty

    @TaskAction
    fun stage() {
        fs.sync {
            from(ui) {
                include("assets/**", "css/**", "data/**", "demo/**", "images/**", "metronome/**", "presets/**")
                // Large local model and IR collections stay out of the app.
                exclude("assets/amps/**", "assets/ir/**")
            }
            into(assets.get().dir("ui"))
        }
    }
}

val stageUiAssets = tasks.register<StageUiAssets>("stageUiAssets") {
    ui.set(repoRoot.resolve("core/ui"))
    outputs.upToDateWhen { false }
}

androidComponents {
    onVariants { variant ->
        variant.sources.jniLibs?.addGeneratedSourceDirectory(cargoBuild, CargoBuild::jniLibs)
        variant.sources.assets?.addGeneratedSourceDirectory(stageUiAssets, StageUiAssets::assets)
    }
}
