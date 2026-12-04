plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
}

// Native side of rustcanvas's plugin channel: the `RustCanvasPlugin` interface, `RustCanvasPluginHost` and the native halves
// of the built-in plugins. No app logic. Copied into a project as `android/rustcanvas-plugin-kit`.
android {
    namespace = "io.github.trmquang93.rustcanvas.plugin"
    compileSdk = 36
    defaultConfig { minSdk = 24 }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_21
        targetCompatibility = JavaVersion.VERSION_21
    }
}
