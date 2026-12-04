//! Finding and reading a scaffolded project (no metadata file: the scaffold's own files are the source of truth).

use crate::fail::Fail;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct Project {
    pub root: PathBuf,
    pub crate_name: String,
    /// Xcode target / app name (iOS only).
    pub app: Option<String>,
    /// The iOS bundle id (`PRODUCT_BUNDLE_IDENTIFIER`), or the Android id when the project has no iOS half.
    pub bundle_id: String,
    /// The Android `applicationId` when it is set. iOS ids are often mixed case, Android packages lower case, so
    /// everything Android (the Kotlin package and folder, `adb`) must use this one: see `android_id`.
    pub application_id: Option<String>,
    pub ios: bool,
    pub android: bool,
}

impl Project {
    /// `explicit` (--project) or the first ancestor of the current directory that holds `build-ios.sh` / `build-android.sh`.
    pub fn find(explicit: Option<&str>) -> Result<Project, Fail> {
        let start = match explicit {
            Some(p) => PathBuf::from(p),
            None => std::env::current_dir()?,
        };
        let start = start
            .canonicalize()
            .map_err(|e| Fail::new(format!("{}: {e}", start.display())))?;
        let found = start
            .ancestors()
            .find(|d| d.join("build-ios.sh").is_file() || d.join("build-android.sh").is_file());
        match (found, explicit) {
            (Some(root), _) if explicit.is_none() || root == start => Project::load(root),
            _ => Err(Fail::new(format!(
                "no rustcanvas project at {} (expected build-ios.sh / build-android.sh; run `rustcanvas new` or pass --project DIR)",
                start.display()
            ))),
        }
    }

    pub fn load(root: &Path) -> Result<Project, Fail> {
        let ios = root.join("build-ios.sh").is_file() && root.join("ios").is_dir();
        let android = root.join("build-android.sh").is_file() && root.join("android").is_dir();
        let script = std::fs::read_to_string(root.join(if ios {
            "build-ios.sh"
        } else {
            "build-android.sh"
        }))?;
        let crate_name = assigned(&script, "CRATE")
            .ok_or_else(|| Fail::new("build script has no CRATE=<name> line"))?;
        let app = if ios { assigned(&script, "APP") } else { None };
        let application_id = std::fs::read_to_string(root.join("android/app/build.gradle.kts"))
            .ok()
            .and_then(|g| {
                let line = g
                    .lines()
                    .find(|l| l.trim_start().starts_with("applicationId"))?;
                Some(line.split('"').nth(1)?.to_string())
            });
        let bundle_id = if ios {
            std::fs::read_to_string(root.join("ios/project.yml"))
                .ok()
                .and_then(|y| yaml_value(&y, "PRODUCT_BUNDLE_IDENTIFIER"))
        } else {
            None
        }
        .or_else(|| application_id.clone())
        .ok_or_else(|| {
            Fail::new("cannot read the bundle id (ios/project.yml or android/app/build.gradle.kts)")
        })?;
        Ok(Project {
            root: root.to_path_buf(),
            crate_name,
            app,
            bundle_id,
            application_id,
            ios,
            android,
        })
    }

    /// The id of the Android app: its `applicationId`, else the bundle id (a project scaffolded with one id for both).
    pub fn android_id(&self) -> &str {
        self.application_id.as_deref().unwrap_or(&self.bundle_id)
    }

    pub fn platforms(&self) -> Vec<&'static str> {
        let mut v = vec![];
        if self.ios {
            v.push("ios");
        }
        if self.android {
            v.push("android");
        }
        v
    }
}

/// `NAME=value` at the start of a line (the scaffolded build scripts).
fn assigned(text: &str, name: &str) -> Option<String> {
    text.lines().find_map(|l| {
        l.strip_prefix(&format!("{name}="))
            .map(|v| v.trim().trim_matches('"').to_string())
    })
}

fn yaml_value(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| {
        l.trim()
            .strip_prefix(&format!("{key}:"))
            .map(|v| v.trim().trim_matches('"').to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_scaffolded_files() {
        let dir =
            std::env::temp_dir().join(format!("rustcanvas-cli-project-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("ios")).unwrap();
        std::fs::write(
            dir.join("build-ios.sh"),
            "#!/bin/sh\nCRATE=demo\nAPP=Demo\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("ios/project.yml"),
            "settings:\n  base:\n    PRODUCT_BUNDLE_IDENTIFIER: com.acme.demo\n",
        )
        .unwrap();
        let p = Project::load(&dir).unwrap();
        assert_eq!(
            (
                p.crate_name.as_str(),
                p.app.as_deref(),
                p.bundle_id.as_str()
            ),
            ("demo", Some("Demo"), "com.acme.demo")
        );
        assert_eq!(p.platforms(), ["ios"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn missing_project_is_an_error() {
        assert!(Project::find(Some("/")).is_err());
    }
}
