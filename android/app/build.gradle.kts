plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
    id("org.jetbrains.kotlin.plugin.serialization")
    id("com.google.devtools.ksp")
}

// Nomor versi naik otomatis di GitHub Actions (nomor build), supaya APK baru
// bisa dipasang menimpa yang lama.
val nomorBuild = (System.getenv("GITHUB_RUN_NUMBER") ?: "1").toInt()

android {
    namespace = "peta.aset"
    compileSdk = 36

    defaultConfig {
        applicationId = "peta.aset"
        minSdk = 26
        targetSdk = 35
        versionCode = nomorBuild
        versionName = "0.1.$nomorBuild"
    }

    signingConfigs {
        // Kunci khusus prototipe, disimpan di repositori supaya setiap APK
        // dari GitHub Actions bisa menimpa versi sebelumnya. Ganti dengan
        // kunci rahasia (GitHub Secrets) sebelum dipakai sungguhan.
        create("prototipe") {
            storeFile = file("kunci-prototipe.jks")
            storePassword = System.getenv("KUNCI_SANDI") ?: "prototipe"
            keyAlias = System.getenv("KUNCI_ALIAS") ?: "prototipe"
            keyPassword = System.getenv("KUNCI_SANDI") ?: "prototipe"
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.getByName("prototipe")
        }
        debug {
            signingConfig = signingConfigs.getByName("prototipe")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        compose = true
    }

    packaging {
        resources.excludes += setOf("META-INF/AL2.0", "META-INF/LGPL2.1", "META-INF/versions/9/OSGI-INF/MANIFEST.MF")
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
    }
}

ksp {
    arg("room.schemaLocation", "$projectDir/schemas")
}

dependencies {
    implementation("peta.aset:inti:0.1.0")

    val composeBom = platform("androidx.compose:compose-bom:2025.09.00")
    implementation(composeBom)
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-core")
    implementation("androidx.compose.ui:ui-tooling-preview")
    debugImplementation("androidx.compose.ui:ui-tooling")

    implementation("androidx.core:core-ktx:1.16.0")
    implementation("androidx.activity:activity-compose:1.10.1")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.9.0")

    implementation("androidx.room:room-runtime:2.7.2")
    implementation("androidx.room:room-ktx:2.7.2")
    ksp("androidx.room:room-compiler:2.7.2")

    implementation("androidx.work:work-runtime-ktx:2.10.1")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.10.2")
    implementation("androidx.exifinterface:exifinterface:1.3.7")

    implementation("org.maplibre.gl:android-sdk:11.13.5")
    implementation("com.journeyapps:zxing-android-embedded:4.3.0")
}
