//! Tiny argument parser: `--flag value`, `--flag=value`, boolean flags, positionals. No prompts, no defaults magic.

use crate::fail::Fail;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Default)]
pub struct Args {
    pub pos: Vec<String>,
    values: HashMap<String, String>,
    bools: HashSet<String>,
}

impl Args {
    /// `valued` flags take one value, `boolean` flags take none; anything else starting with `-` is a usage error.
    pub fn parse(tokens: &[String], valued: &[&str], boolean: &[&str]) -> Result<Args, Fail> {
        let mut a = Args::default();
        let mut i = 0;
        while i < tokens.len() {
            let t = &tokens[i];
            i += 1;
            let Some(flag) = t.strip_prefix("--") else {
                if t.starts_with('-') && t.len() > 1 {
                    return Err(Fail::usage(format!("unknown option: {t}")));
                }
                a.pos.push(t.clone());
                continue;
            };
            let (name, inline) = match flag.split_once('=') {
                Some((n, v)) => (n, Some(v.to_string())),
                None => (flag, None),
            };
            if boolean.contains(&name) {
                if inline.is_some() {
                    return Err(Fail::usage(format!("--{name} takes no value")));
                }
                a.bools.insert(name.to_string());
            } else if valued.contains(&name) {
                let v = match inline {
                    Some(v) => v,
                    None => {
                        i += 1;
                        tokens
                            .get(i - 1)
                            .cloned()
                            .ok_or_else(|| Fail::usage(format!("--{name} needs a value")))?
                    }
                };
                a.values.insert(name.to_string(), v);
            } else {
                return Err(Fail::usage(format!("unknown option: --{name}")));
            }
        }
        Ok(a)
    }
    pub fn value(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
    }
    pub fn flag(&self, name: &str) -> bool {
        self.bools.contains(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn t(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn parses_values_flags_and_positionals() {
        let a = Args::parse(
            &t("ios --release --device=ABC --then x"),
            &["device", "then"],
            &["release"],
        )
        .unwrap();
        assert_eq!(a.pos, ["ios"]);
        assert!(a.flag("release"));
        assert_eq!(a.value("device"), Some("ABC"));
        assert_eq!(a.value("then"), Some("x"));
    }

    #[test]
    fn rejects_unknown_and_missing_values() {
        assert_eq!(Args::parse(&t("--nope"), &[], &[]).unwrap_err().code, 2);
        assert_eq!(Args::parse(&t("-x"), &[], &[]).unwrap_err().code, 2);
        assert!(Args::parse(&t("--device"), &["device"], &[]).is_err());
        assert!(Args::parse(&t("--release=1"), &[], &["release"]).is_err());
    }
}
