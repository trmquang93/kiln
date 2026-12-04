// Root of the RustCanvasPluginKit-Android mirror. Added by scripts/mirror-kits.sh (the monorepo's kit folder has no settings file:
// inside an app, the app's own settings include it). The single module here is the kit itself, so the JitPack coordinate is
// com.github.trmquang93:RustCanvasPluginKit-Android:<tag>.
pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
    plugins {
        id("com.android.library") version "8.13.2"
        id("org.jetbrains.kotlin.android") version "2.3.21"
    }
}
dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
    }
}
rootProject.name = "RustCanvasPluginKit-Android"
