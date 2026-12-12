plugins {
    kotlin("jvm") version "2.2.21"
    kotlin("plugin.serialization") version "2.2.21"
}

group = "peta.aset"
version = "0.1.0"

java {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
}

kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
    }
}

dependencies {
    api("org.jetbrains.kotlinx:kotlinx-serialization-json:1.9.0")
    api("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.10.2")
    api("com.squareup.okhttp3:okhttp:4.12.0")
    testImplementation(kotlin("test"))
    testImplementation("junit:junit:4.13.2")
}

tasks.test {
    useJUnit()
    // Uji ujung-ke-ujung memakai server sungguhan bila PETA_UJI_URL diisi.
    environment("PETA_UJI_URL", System.getenv("PETA_UJI_URL") ?: "")
    environment("PETA_UJI_SANDI", System.getenv("PETA_UJI_SANDI") ?: "")
    testLogging { events("passed", "skipped", "failed"); showStandardStreams = true }
}
