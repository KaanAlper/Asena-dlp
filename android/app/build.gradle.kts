plugins {
    id("com.android.application")
}

// The release workflow passes the version it computed; local builds get a dev version.
val appVersion = System.getenv("ASENA_VERSION") ?: "0.1.0"
// Minutes since 2024-01-01: grows with time, so every newer APK installs over an older one.
val appVersionCode = (System.getenv("ASENA_VERSION_CODE") ?: ((System.currentTimeMillis() / 1000 - 1704067200) / 60).toString()).toInt()

android {
    namespace = "dev.asena.dlp"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.kaanalper.asenadlp"
        minSdk = 26
        targetSdk = 34
        versionCode = appVersionCode
        versionName = appVersion
    }

    val keystore = System.getenv("ASENA_KEYSTORE")
    signingConfigs {
        if (keystore != null) {
            create("release") {
                storeFile = file(keystore)
                storePassword = System.getenv("ASENA_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("ASENA_KEY_ALIAS")
                keyPassword = System.getenv("ASENA_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = if (keystore != null) signingConfigs.getByName("release") else signingConfigs.getByName("debug")
        }
    }

    // libpython.so, libffmpeg.so and friends are executed from the native library directory.
    packaging {
        jniLibs {
            useLegacyPackaging = true
        }
    }

    splits {
        abi {
            isEnable = true
            reset()
            include("arm64-v8a", "armeabi-v7a", "x86_64")
            isUniversalApk = true
        }
    }
}

// youtubedl-android still ships Kotlin 1.7's jdk7/jdk8 stdlib jars; since 1.8 their classes live in kotlin-stdlib itself.
configurations.all {
    exclude(group = "org.jetbrains.kotlin", module = "kotlin-stdlib-jdk7")
    exclude(group = "org.jetbrains.kotlin", module = "kotlin-stdlib-jdk8")
}

dependencies {
    // Only for FileProvider (installing updates, opening files).
    implementation("androidx.core:core:1.13.1")
    // Python, ffmpeg, aria2c and QuickJS as native libraries, the same ones Seal ships.
    implementation("io.github.junkfood02.youtubedl-android:library:0.18.1")
    implementation("io.github.junkfood02.youtubedl-android:ffmpeg:0.18.1")
    implementation("io.github.junkfood02.youtubedl-android:aria2c:0.18.1")
}
