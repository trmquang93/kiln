plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
}

// Native side of kiln's plugin channel: the `KilnPlugin` interface, `KilnPluginHost` and the native halves
// of the built-in plugins. No app logic. Copied into a project as `android/kiln-plugin-kit`.
android {
    namespace = "dev.kiln.plugin"
    compileSdk = 36
    defaultConfig { minSdk = 24 }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_21
        targetCompatibility = JavaVersion.VERSION_21
    }
}
