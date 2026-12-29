import java.io.File

plugins {
    id("com.android.application") version "8.7.0"
}

val repositoryRoot = rootDir.parentFile.parentFile
val rustTarget = "aarch64-linux-android"
val rustLibrary = repositoryRoot.resolve("target/$rustTarget/release/libmeng_android.so")
val androidHome = System.getenv("ANDROID_HOME")
    ?: System.getenv("ANDROID_SDK_ROOT")
    ?: throw GradleException("ANDROID_HOME or ANDROID_SDK_ROOT must be set")
val ndkDirectory = File(androidHome, "ndk/27.0.12077973")
val rustLinker = File(
    ndkDirectory,
    "toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android24-clang"
)

android {
    namespace = "com.meng.app"
    compileSdk = 35
    ndkVersion = "27.0.12077973"

    defaultConfig {
        applicationId = "com.meng.app"
        minSdk = 24
        targetSdk = 35
        versionCode = 1
        versionName = "0.1.0"
        ndk {
            abiFilters += listOf("arm64-v8a")
        }
        externalNativeBuild {
            cmake {
                arguments += listOf("-DMENG_RUST_LIBRARY=${rustLibrary.absolutePath}")
            }
        }
    }

    externalNativeBuild {
        cmake {
            path = file("src/main/cpp/CMakeLists.txt")
            version = "3.22.1"
        }
    }

    sourceSets {
        getByName("main").jniLibs.srcDir("build/rustJniLibs")
    }
}

tasks.register<Exec>("buildMengRust") {
    group = "build"
    description = "Builds the Rust Meng Core Android library."
    workingDir = repositoryRoot
    commandLine(
        "cargo",
        "build",
        "--release",
        "-p",
        "meng-android",
        "--target",
        rustTarget,
        "--locked"
    )
    environment(
        "CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER",
        rustLinker.absolutePath
    )
    doFirst {
        if (!rustLinker.isFile) {
            throw GradleException("Android NDK linker not found: $rustLinker")
        }
    }
    doLast {
        if (!rustLibrary.isFile) {
            throw GradleException("Rust library was not produced: $rustLibrary")
        }
        val outputDirectory = layout.buildDirectory
            .dir("rustJniLibs/arm64-v8a")
            .get()
            .asFile
        outputDirectory.mkdirs()
        rustLibrary.copyTo(
            outputDirectory.resolve("libmeng_android.so"),
            overwrite = true
        )
    }
}

// CMake links against the Rust library and JNI packaging needs its .so file.
// Make the Rust build a prerequisite of every task that consumes it.
tasks.configureEach {
    if (name == "preBuild" ||
        name.startsWith("externalNativeBuild") ||
        (name.startsWith("merge") && name.contains("JniLib"))
    ) {
        dependsOn("buildMengRust")
    }
}
