// Soundshed Guitar's Rust Rune UI for Android. See docs/plans/rune-android.md. Versions follow the
// other Android projects (android/, nanoq/android/).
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

rootProject.name = "SoundshedRune"
include(":app")
