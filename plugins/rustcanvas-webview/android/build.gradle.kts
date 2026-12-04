plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
    `maven-publish`
    signing
}

// `rustcanvas plugin publish` rewrites this line; it equals `version` in rustcanvas-plugin.toml.
version = "0.1.0"
group = "io.github.trmquang93.rustcanvas"

android {
    namespace = "io.github.trmquang93.rustcanvas.webview"
    compileSdk = 36
    defaultConfig { minSdk = 24 }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_21
        targetCompatibility = JavaVersion.VERSION_21
    }
    publishing { singleVariant("release") { withSourcesJar() } }
}

dependencies {
    // The app replaces this with its own copy of the kit (`rustcanvas plugin add` adds the substitution).
    implementation("com.github.trmquang93:RustCanvasPluginKit-Android:v0.1.0")   // JitPack: the version is the git tag
}

// Publishing, used by `rustcanvas plugin publish --maven central|github|local`. Credentials come from the environment only.
afterEvaluate {
    val target = (findProperty("rustCanvasMaven") as String?) ?: "local"
    publishing {
        publications {
            register<MavenPublication>("release") {
                from(components["release"])
                groupId = "io.github.trmquang93.rustcanvas"
                artifactId = "rustcanvas-webview"
                version = project.version.toString()
                pom {
                    name.set("rustcanvas-webview")
                    description.set("web view widget for rustcanvas")
                    url.set("https://github.com/rustcanvas-rs/rustcanvas-webview")
                    licenses { license { name.set("MIT OR Apache-2.0") } }
                    developers { developer { name.set("your name") } }
                    scm { url.set("https://github.com/rustcanvas-rs/rustcanvas-webview") }
                }
            }
        }
        repositories {
            when (target) {
                "central" -> maven {
                    // Maven Central through the Central Portal's OSSRH staging API; `rustcanvas plugin publish` finishes the upload.
                    url = uri("https://ossrh-staging-api.central.sonatype.com/service/local/staging/deploy/maven2/")
                    credentials {
                        username = System.getenv("MAVEN_USERNAME")
                        password = System.getenv("MAVEN_PASSWORD")
                    }
                }
                "github" -> maven {
                    url = uri("https://maven.pkg.github.com/" + (System.getenv("GITHUB_REPOSITORY") ?: "rustcanvas-rs/rustcanvas-webview"))
                    credentials {
                        username = System.getenv("GITHUB_ACTOR") ?: "token"
                        password = System.getenv("GITHUB_TOKEN")
                    }
                }
            }
        }
    }
    signing {
        // Maven Central requires signatures. Key and password: ORG_GRADLE_PROJECT_signingInMemoryKey / ...KeyPassword.
        isRequired = target == "central"
        val key = findProperty("signingInMemoryKey") as String?
        if (key != null) useInMemoryPgpKeys(key, findProperty("signingInMemoryKeyPassword") as String?)
        sign(publishing.publications)
    }
}
