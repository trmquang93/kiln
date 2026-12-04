# RustCanvasPluginKit-Android

Native (Kotlin) side of [RustCanvas](https://github.com/trmquang93/rustcanvas)'s plugin channel: `RustCanvasPlugin`, `RustCanvasPluginHost`, the widget API and the native halves of the built-in plugins.

**This repository is a read-only mirror.** Its history is `git subtree split` of `hosts/android/rustcanvas-plugin-kit` in the monorepo (plus the build files the monorepo's copy does not need: `settings.gradle.kts`, the Gradle wrapper, `jitpack.yml`, a publishing block). Send changes to the monorepo; `scripts/mirror-kits.sh` pushes them here.

## Use

```kotlin
// settings.gradle.kts
dependencyResolutionManagement { repositories { google(); mavenCentral(); maven { url = uri("https://jitpack.io") } } }

// build.gradle.kts of the module
dependencies { implementation("com.github.trmquang93:RustCanvasPluginKit-Android:v0.1.0") }
```

Inside a RustCanvas app the app's own copy (`android/rustcanvas-plugin-kit`) replaces this dependency (`rustcanvas plugin add` writes the substitution).
