pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}
rootProject.name = "peta-aset-android"

// Logika sinkron (Kotlin murni) yang juga diuji tanpa Android.
includeBuild("inti")
include(":app")
