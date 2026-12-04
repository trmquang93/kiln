plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
    `maven-publish`
    signing
}

// `rustcanvas plugin publish` rewrites this line; it equals `version` in rustcanvas-plugin.toml.
version = "0.1.0"
group = "__GROUP__"

android {
    namespace = "__KOTLIN_PKG__"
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
    implementation("__KIT_MAVEN__:__KIT_MAVEN_VERSION__")   // JitPack: the version is the git tag
}

// Publishing, used by `rustcanvas plugin publish --maven central|github|local`. Credentials come from the environment only.
afterEvaluate {
    val target = (findProperty("rustCanvasMaven") as String?) ?: "local"
    publishing {
        publications {
            register<MavenPublication>("release") {
                from(components["release"])
                groupId = "__GROUP__"
                artifactId = "__ARTIFACT__"
                version = project.version.toString()
                pom {
                    name.set("__ARTIFACT__")
                    description.set("__NS__ plugin for rustcanvas")
                    url.set("https://github.com/__OWNER__/__NAME__")
                    licenses { license { name.set("MIT OR Apache-2.0") } }
                    developers { developer { name.set("your name") } }
                    scm { url.set("https://github.com/__OWNER__/__NAME__") }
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
                    url = uri("https://maven.pkg.github.com/" + (System.getenv("GITHUB_REPOSITORY") ?: "__OWNER__/__NAME__"))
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
