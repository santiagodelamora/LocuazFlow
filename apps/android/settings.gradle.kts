// LocuazFlow for Android: the setup app and the dictation keyboard (IME).
// The Rust core is built by ../../scripts/build-android-core.sh (run
// automatically before each build, see app/build.gradle.kts).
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

rootProject.name = "LocuazFlow"
include(":app")
