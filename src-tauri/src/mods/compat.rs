//! Compatibility and conflict checks based on what mods declare about themselves.
use super::{metadata::Dependency, ModFile};
use crate::minecraft::loaders::Loader;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Serialize, Clone)]
pub struct Issue {
    /// "error" (the game will likely not start) or "warning".
    pub level: &'static str,
    pub message: String,
}

fn numbers(v: &str) -> Option<Vec<u64>> {
    let core = v.split(['-', '+']).next().unwrap_or(v);
    core.split('.').map(|p| p.parse().ok()).collect()
}

fn cmp(a: &[u64], b: &[u64]) -> std::cmp::Ordering {
    let n = a.len().max(b.len());
    (0..n)
        .map(|i| a.get(i).unwrap_or(&0).cmp(b.get(i).unwrap_or(&0)))
        .find(|o| o.is_ne())
        .unwrap_or(std::cmp::Ordering::Equal)
}

/// Fabric style predicate: space separated terms that must all hold.
fn semver_term(term: &str, v: &[u64]) -> Option<bool> {
    if term == "*" {
        return Some(true);
    }
    let ops = [">=", "<=", ">", "<", "=", "~", "^"];
    let (op, rest) = ops
        .iter()
        .find_map(|o| term.strip_prefix(o).map(|r| (*o, r)))
        .unwrap_or(("=", term));
    let rest = rest.split(['-', '+']).next()?;
    if rest.ends_with(".x") || rest.ends_with(".X") || rest.ends_with(".*") {
        let prefix = numbers(&rest[..rest.len() - 2])?;
        return Some(v.len() >= prefix.len() && v[..prefix.len()] == prefix[..]);
    }
    let t = numbers(rest)?;
    let o = cmp(v, &t);
    Some(match op {
        ">=" => o.is_ge(),
        "<=" => o.is_le(),
        ">" => o.is_gt(),
        "<" => o.is_lt(),
        "~" => {
            o.is_ge() && v.first() == t.first() && v.get(1).unwrap_or(&0) == t.get(1).unwrap_or(&0)
        }
        "^" => o.is_ge() && v.first() == t.first(),
        _ => o.is_eq(),
    })
}

/// Maven ranges used by Forge: "[1.20,1.21)", "[1.20.1]", "[47,)".
fn maven_range(range: &str, v: &[u64]) -> Option<bool> {
    let mut rest = range.trim();
    let mut any = false;
    while !rest.is_empty() {
        let lower_inc = rest.starts_with('[');
        let end = rest.find([']', ')'])?;
        let upper_inc = rest[end..].starts_with(']');
        let inner = &rest[1..end];
        let matches = match inner.split_once(',') {
            None => cmp(v, &numbers(inner.trim())?).is_eq(),
            Some((lo, hi)) => {
                let lo_ok = lo.trim().is_empty() || {
                    let o = cmp(v, &numbers(lo.trim())?);
                    o.is_gt() || (lower_inc && o.is_eq())
                };
                let hi_ok = hi.trim().is_empty() || {
                    let o = cmp(v, &numbers(hi.trim())?);
                    o.is_lt() || (upper_inc && o.is_eq())
                };
                lo_ok && hi_ok
            }
        };
        any |= matches;
        rest = rest[end + 1..].trim_start_matches([',', ' ']);
    }
    Some(any)
}

/// `None` when the version or range cannot be understood.
pub fn satisfies(version: &str, ranges: &[String]) -> Option<bool> {
    let v = numbers(version)?;
    let mut unknown = false;
    for r in ranges {
        let result = if r.starts_with('[') || r.starts_with('(') {
            maven_range(r, &v)
        } else {
            r.split_whitespace()
                .map(|t| semver_term(t, &v))
                .try_fold(true, |acc, x| x.map(|x| acc && x))
        };
        match result {
            Some(true) => return Some(true),
            Some(false) => {}
            None => unknown = true,
        }
    }
    if unknown || ranges.is_empty() {
        None
    } else {
        Some(false)
    }
}

fn loader_ok(instance: Loader, declared: &[String]) -> bool {
    declared.is_empty()
        || declared.iter().any(|d| d == instance.name())
        // Quilt runs Fabric mods.
        || (instance == Loader::Quilt && declared.iter().any(|d| d == "fabric"))
}

pub fn check(mods: &mut [ModFile], loader: Loader, mc_version: &str) {
    let mut present: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for m in mods.iter().filter(|m| m.enabled && !m.meta.id.is_empty()) {
        present
            .entry(m.meta.id.clone())
            .or_default()
            .push((m.file_name.clone(), m.meta.version.clone()));
        for p in &m.meta.provides {
            present.entry(p.clone()).or_default();
        }
    }
    // Provided by the game or the loader itself, not by a jar in the folder.
    let builtin = [
        "java",
        "fabricloader",
        "quilt_loader",
        "quilt_base",
        "forge",
        "neoforge",
        "mixinextras",
    ];

    for m in mods.iter_mut() {
        m.issues.clear();
        if !m.enabled {
            continue;
        }
        let mut add = |level, message: String| m.issues.push(Issue { level, message });
        if loader == Loader::Vanilla {
            add("warning", "Instalacja Vanilla nie ładuje modów".into());
            continue;
        }
        if !loader_ok(loader, &m.meta.loaders) {
            add(
                "error",
                format!(
                    "Mod dla {}, a instalacja używa {}",
                    m.meta.loaders.join("/"),
                    loader.name()
                ),
            );
            continue;
        }
        if m.meta.loaders.is_empty() {
            add("warning", "Nie można odczytać informacji o modzie".into());
        }
        if present.get(&m.meta.id).is_some_and(|v| v.len() > 1) {
            add(
                "error",
                format!("Duplikat: więcej niż jeden plik moda '{}'", m.meta.id),
            );
        }
        for Dependency { id, ranges } in &m.meta.depends {
            if id == "minecraft" {
                if satisfies(mc_version, ranges) == Some(false) {
                    add(
                        "error",
                        format!("Wymaga Minecrafta {}", ranges.join(" lub ")),
                    );
                }
            } else if !builtin.contains(&id.as_str()) && !present.contains_key(id) {
                // Bundled (jar-in-jar) libraries are not visible here, hence only a warning.
                add("warning", format!("Możliwy brak zależności: {id}"));
            }
        }
        for Dependency { id, ranges } in &m.meta.breaks {
            if let Some(found) = present.get(id) {
                let hit = found.iter().any(|(_, v)| {
                    satisfies(v, ranges) != Some(false) || ranges.iter().any(|r| r == "*")
                });
                if hit {
                    add("error", format!("Konflikt z modem '{id}'"));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mods::metadata::ModMeta;

    fn s(v: &str) -> Vec<String> {
        vec![v.into()]
    }

    #[test]
    fn ranges() {
        assert_eq!(satisfies("1.21.1", &s(">=1.21 <1.22")), Some(true));
        assert_eq!(satisfies("1.20.4", &s("~1.21")), Some(false));
        assert_eq!(satisfies("1.21.4", &s("1.21.x")), Some(true));
        assert_eq!(satisfies("26.1", &s(">=1.21")), Some(true));
        assert_eq!(satisfies("1.20.1", &s("[1.20,1.21)")), Some(true));
        assert_eq!(satisfies("1.21", &s("[1.20,1.21)")), Some(false));
        assert_eq!(satisfies("24w14a", &s(">=1.21")), None);
    }

    #[test]
    fn detects_problems() {
        let make = |file: &str, id: &str, loader: &str, deps: Vec<Dependency>| ModFile {
            file_name: file.into(),
            enabled: true,
            size: 0,
            issues: vec![],
            meta: ModMeta {
                id: id.into(),
                name: id.into(),
                version: "1.0".into(),
                loaders: s(loader),
                depends: deps,
                ..Default::default()
            },
        };
        let mut mods = vec![
            make(
                "a.jar",
                "a",
                "fabric",
                vec![Dependency {
                    id: "minecraft".into(),
                    ranges: s("1.20.x"),
                }],
            ),
            make("a2.jar", "a", "fabric", vec![]),
            make("b.jar", "b", "forge", vec![]),
            make(
                "c.jar",
                "c",
                "fabric",
                vec![Dependency {
                    id: "missing".into(),
                    ranges: s("*"),
                }],
            ),
        ];
        check(&mut mods, Loader::Fabric, "1.21.1");
        assert_eq!(mods[0].issues.len(), 2);
        assert_eq!(mods[1].issues[0].level, "error");
        assert!(mods[2].issues[0].message.contains("forge"));
        assert_eq!(mods[3].issues[0].level, "warning");
    }
}
