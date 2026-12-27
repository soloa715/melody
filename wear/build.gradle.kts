import groovy.json.JsonSlurper

plugins {
    // The version Tauri's own Android project uses, so its Gradle wrapper builds this too.
    id("com.android.application") version "9.5.2"
}

// The same version as the phone app.
val melody = (JsonSlurper().parse(file("../src-tauri/tauri.conf.json")) as Map<*, *>)["version"] as String
val keystore: String? = System.getenv("ANDROID_KEYSTORE_FILE")

android {
    namespace = "com.melody.wear"
    compileSdk = 36

    defaultConfig {
        // Google Play services only lets a watch and a phone app talk when the id and the
        // signing key of both are the same.
        applicationId = "com.melody.app"
        minSdk = 28
        targetSdk = 35
        versionName = melody
        val (major, minor, patch) = melody.split('.').map { it.toInt() }
        versionCode = major * 1_000_000 + minor * 1000 + patch
    }

    signingConfigs {
        if (keystore != null) create("release") {
            storeFile = file(keystore)
            storePassword = System.getenv("ANDROID_KEYSTORE_PASSWORD")
            keyAlias = System.getenv("ANDROID_KEY_ALIAS")
            keyPassword = System.getenv("ANDROID_KEY_PASSWORD")
        }
    }

    buildTypes {
        release {
            // Small enough as it is, and this way it is what was tried on the emulator.
            isMinifyEnabled = false
            signingConfig = signingConfigs.findByName("release")
        }
    }

    // Finds and opens songs on YouTube, the same as in the phone app.
    sourceSets.getByName("main").java.srcDir("../src-tauri/plugins/newpipe/android/src/youtube/java")

    compileOptions {
        isCoreLibraryDesugaringEnabled = true
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    lint {
        checkReleaseBuilds = false
    }
}

dependencies {
    // GPL-3.0: https://github.com/TeamNewPipe/NewPipeExtractor
    implementation("com.github.teamnewpipe:NewPipeExtractor:v0.27.1")
    coreLibraryDesugaring("com.android.tools:desugar_jdk_libs_nio:2.1.5")
    implementation("com.google.android.gms:play-services-wearable:20.0.1")
}
