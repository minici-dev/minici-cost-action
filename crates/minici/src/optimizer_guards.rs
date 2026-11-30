//! Equivalence classes and behaviour guards for optimizer rules (`MINICI-*`).
//!
//! The optimizer swaps CI steps with static patterns. Some swaps are not behaviour-equivalent
//! (see `docs/OPTIMIZER_RULES.md`). This module classifies every rule and holds the guards that
//! stop a swap when the repo uses something the replacement cannot honour.

use std::fs;
use std::path::Path;

/// How closely a rewritten step matches the original.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Equivalence {
    /// Same behaviour; written by `--apply`.
    Exact,
    /// Same intent, different resolver/linter/runner details; written only with `--allow-near`.
    Near,
    /// Different behaviour; suggestion text only, never written.
    NotEquivalent,
}

impl Equivalence {
    pub fn as_str(self) -> &'static str {
        match self {
            Equivalence::Exact => "EXACT",
            Equivalence::Near => "NEAR",
            Equivalence::NotEquivalent => "NOT_EQUIVALENT",
        }
    }
}

/// Equivalence class of a rule id. Shrink and migrate config edits are `EXACT` by default.
pub fn equivalence_of(rule_id: &str) -> Equivalence {
    match rule_id {
        // A shallow, blobless checkout drops history and tags: same intent, but not behaviour-equal for
        // history-dependent tools (setuptools-scm, `git describe`, changelogs), so it needs `--allow-near`.
        "MINICI-RUST-012A" | "MINICI-RUST-012B" | "MINICI-RUST-012D" | "MINICI-RUST-012E" | "MINICI-SHRINK-003" => {
            Equivalence::Near
        }
        "MINICI-RUST-012C" | "MINICI-RUST-EVERYWHERE-013" => Equivalence::NotEquivalent,
        _ => Equivalence::Exact,
    }
}

/// Python files that can declare flake8 plugins or black settings.
const PY_CONFIG_FILES: &[&str] = &[
    "requirements.txt",
    "requirements-dev.txt",
    "requirements_dev.txt",
    "dev-requirements.txt",
    "requirements/dev.txt",
    "pyproject.toml",
    "setup.cfg",
    "tox.ini",
    ".flake8",
];

/// `[tool.black]` keys that `ruff format` honours. Any other key blocks the ruff swap.
const RUFF_HONOURED_BLACK_KEYS: &[&str] = &[
    "line-length",
    "target-version",
    "skip-string-normalization",
    "skip-magic-trailing-comma",
    "include",
    "exclude",
    "extend-exclude",
    "force-exclude",
];

/// ESLint config files that can declare plugins, extends or custom rules.
const ESLINT_CONFIG_FILES: &[&str] = &[
    ".eslintrc",
    ".eslintrc.json",
    ".eslintrc.js",
    ".eslintrc.cjs",
    ".eslintrc.mjs",
    ".eslintrc.yml",
    ".eslintrc.yaml",
    "eslint.config.js",
    "eslint.config.mjs",
    "eslint.config.cjs",
    "eslint.config.ts",
    "eslint.config.mts",
    "eslint.config.cts",
];

/// Returns why the flake8/black -> `ruff` swap must not run, or `None` when ruff can take over.
pub fn ruff_blocker(repo_dir: &Path) -> Option<String> {
    for name in PY_CONFIG_FILES {
        let Some(text) = read_text(&repo_dir.join(name)) else {
            continue;
        };
        let low = text.to_ascii_lowercase();
        if let Some(pkg) = find_flake8_plugin(&low) {
            return Some(format!(
                "flake8 plugin `{pkg}` declared in {name}; ruff cannot run flake8 plugins"
            ));
        }
        if let Some(body) = section_body(&low, "[flake8]") {
            let requires_plugins = body.iter().any(|l| {
                let key = l.split(['=', ':']).next().unwrap_or("").trim();
                key == "require-plugins" || key == "require_plugins"
            });
            if requires_plugins {
                return Some(format!("[flake8] require-plugins in {name}; ruff cannot run flake8 plugins"));
            }
        }
    }
    let pyproject = read_text(&repo_dir.join("pyproject.toml"))?.to_ascii_lowercase();
    let black = section_body(&pyproject, "[tool.black]")?;
    for line in black {
        let key = line.split('=').next().unwrap_or("").trim();
        if key.is_empty() || key.starts_with('#') {
            continue;
        }
        if !RUFF_HONOURED_BLACK_KEYS.contains(&key) {
            return Some(format!("[tool.black] `{key}` is not honoured by `ruff format`"));
        }
    }
    None
}

/// Returns why the eslint/prettier -> biome swap must not run, or `None` when biome can take over.
pub fn biome_blocker(repo_dir: &Path) -> Option<String> {
    let mut texts: Vec<(String, String)> = Vec::new();
    for name in ESLINT_CONFIG_FILES {
        if let Some(t) = read_text(&repo_dir.join(name)) {
            texts.push(((*name).to_string(), t));
        }
    }
    if let Some(pkg) = read_text(&repo_dir.join("package.json")) {
        if pkg.contains("\"eslintConfig\"") {
            texts.push(("package.json eslintConfig".to_string(), pkg));
        }
    }
    for (name, text) in &texts {
        if let Some(reason) = eslint_blocker_reason(text) {
            return Some(format!("{name}: {reason}; biome does not support it"));
        }
    }
    if let Ok(entries) = fs::read_dir(repo_dir) {
        for entry in entries.flatten() {
            let fname = entry.file_name().to_string_lossy().to_string();
            if fname.starts_with(".prettierrc") {
                if let Some(t) = read_text(&entry.path()) {
                    if t.to_ascii_lowercase().contains("plugins") {
                        return Some(format!("{fname}: prettier plugins; biome does not run them"));
                    }
                }
            }
        }
    }
    None
}

fn eslint_blocker_reason(text: &str) -> Option<String> {
    let low = text.to_ascii_lowercase();
    if low.contains("plugin:") {
        return Some("`plugin:` shareable config".to_string());
    }
    for raw in low.lines() {
        let line = raw.trim();
        if is_key(line, "plugins") {
            return Some("eslint plugins".to_string());
        }
        if is_key(line, "extends") {
            return Some("eslint extends".to_string());
        }
        if let Some(key) = quoted_key(line) {
            if key.contains('/') {
                return Some(format!("custom/plugin rule `{key}`"));
            }
        }
    }
    None
}

/// `true` when `line` starts with `key` as an object key (`key:`, `"key":`, `'key':`).
fn is_key(line: &str, key: &str) -> bool {
    let t = line.trim_start_matches(['"', '\'']);
    match t.strip_prefix(key) {
        Some(rest) => rest.trim_start_matches(['"', '\'']).trim_start().starts_with(':'),
        None => false,
    }
}

/// Returns the key of a line that starts with a quoted object key (`"react/no-x": "error"`).
fn quoted_key(line: &str) -> Option<&str> {
    let quote = line.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let rest = &line[1..];
    let end = rest.find(quote)?;
    let after = rest[end + 1..].trim_start();
    if after.starts_with(':') {
        Some(&rest[..end])
    } else {
        None
    }
}

/// Finds a declared `flake8-*` / `flake8_*` plugin package in lowercased config text.
fn find_flake8_plugin(low: &str) -> Option<String> {
    for needle in ["flake8-", "flake8_"] {
        let mut from = 0;
        while let Some(pos) = low[from..].find(needle) {
            let start = from + pos;
            let prev_alnum = low[..start].chars().last().is_some_and(|c| c.is_ascii_alphanumeric());
            let token: String = low[start..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            if !prev_alnum && token.len() > needle.len() {
                return Some(token);
            }
            from = start + needle.len();
        }
    }
    None
}

/// Returns the `[section]` body lines of an ini/toml text (lowercased input), up to the next header.
fn section_body<'a>(text: &'a str, header: &str) -> Option<Vec<&'a str>> {
    let mut body = Vec::new();
    let mut inside = false;
    let mut found = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') && t.ends_with(']') {
            inside = t == header;
            found |= inside;
            continue;
        }
        if inside && !t.is_empty() && !t.starts_with('#') && !t.starts_with(';') {
            body.push(t);
        }
    }
    if found {
        Some(body)
    } else {
        None
    }
}

fn read_text(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok()
}

/// ARM64 verdict for one job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArmGuard {
    /// Every image and action is known to run on arm64.
    Ok,
    /// A known x86-only image, action or platform pin. Never migrated.
    Skip(String),
    /// Reference not in either list. Not migrated until a human checks it.
    Check(String),
}

/// Images and actions with no arm64 build (known list only).
const X86_ONLY_REFS: &[&str] = &["amd64/", "microsoft/mssql-server-linux", "oracle/database"];

/// Images and actions known to publish arm64 builds (known list only).
const ARM64_READY_REFS: &[&str] = &[
    "actions/",
    "docker/",
    "astral-sh/",
    "swatinem/",
    "dtolnay/",
    "taiki-e/",
    "./",
    "node:",
    "python:",
    "golang:",
    "rust:",
    "alpine:",
    "ubuntu:",
    "debian:",
    "postgres:",
    "redis:",
    "mysql:",
    "nginx:",
];

/// Classifies one job's text (YAML lines) for ARM64 migration.
pub fn arm64_job_guard(job_text: &str) -> ArmGuard {
    let low = job_text.to_ascii_lowercase();
    if low.contains("linux/amd64") {
        return ArmGuard::Skip("job pins `linux/amd64`".to_string());
    }
    let mut check: Option<String> = None;
    for raw in low.lines() {
        let t = raw.trim().trim_start_matches("- ").trim();
        let Some(v) = t.strip_prefix("image:").or_else(|| t.strip_prefix("uses:")) else {
            continue;
        };
        let value = v
            .trim()
            .trim_matches(|c| c == '"' || c == '\'')
            .split(" #")
            .next()
            .unwrap_or("")
            .trim()
            .trim_start_matches("docker://");
        if value.is_empty() {
            continue;
        }
        if X86_ONLY_REFS.iter().any(|p| value.starts_with(p)) {
            return ArmGuard::Skip(format!("`{value}` has no arm64 build"));
        }
        if ARM64_READY_REFS.iter().any(|p| value.starts_with(p)) {
            continue;
        }
        check.get_or_insert_with(|| format!("`{value}`: arm64 support not in known list"));
    }
    match check {
        Some(reason) => ArmGuard::Check(reason),
        None => ArmGuard::Ok,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(tag: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("minici_guard_{}_{}", std::process::id(), tag));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for (name, body) in files {
            fs::write(dir.join(name), body).unwrap();
        }
        dir
    }

    #[test]
    fn equivalence_classes_match_docs() {
        assert_eq!(equivalence_of("MINICI-RUST-012A"), Equivalence::Near);
        assert_eq!(equivalence_of("MINICI-RUST-012B"), Equivalence::Near);
        assert_eq!(equivalence_of("MINICI-RUST-012C"), Equivalence::NotEquivalent);
        assert_eq!(equivalence_of("MINICI-RUST-012D"), Equivalence::Near);
        assert_eq!(equivalence_of("MINICI-RUST-012E"), Equivalence::Near);
        assert_eq!(equivalence_of("MINICI-RUST-EVERYWHERE-013"), Equivalence::NotEquivalent);
        assert_eq!(equivalence_of("MINICI-SHRINK-001"), Equivalence::Exact);
        assert_eq!(equivalence_of("MINICI-SHRINK-GL1"), Equivalence::Exact);
        assert_eq!(equivalence_of("MINICI-SHRINK-002"), Equivalence::Exact);
    }

    #[test]
    fn ruff_guard_blocks_flake8_plugin_positive_and_allows_plain_flake8() {
        let bad = fixture("ruff_plugin", &[("requirements-dev.txt", "flake8==7.0\nflake8-bugbear>=24\n")]);
        assert!(ruff_blocker(&bad).unwrap().contains("flake8-bugbear"));
        let ok = fixture("ruff_plain", &[("requirements-dev.txt", "flake8==7.0\nblack==24.1\n")]);
        assert_eq!(ruff_blocker(&ok), None);
    }

    #[test]
    fn ruff_guard_blocks_unhonoured_black_option_and_allows_honoured_ones() {
        let bad = fixture(
            "ruff_black_bad",
            &[("pyproject.toml", "[tool.black]\nline-length = 100\npreview = true\n")],
        );
        assert!(ruff_blocker(&bad).unwrap().contains("preview"));
        let ok = fixture(
            "ruff_black_ok",
            &[("pyproject.toml", "[tool.black]\nline-length = 100\nskip-string-normalization = true\n")],
        );
        assert_eq!(ruff_blocker(&ok), None);
    }

    #[test]
    fn ruff_guard_blocks_flake8_require_plugins() {
        let bad = fixture("ruff_req", &[(".flake8", "[flake8]\nmax-line-length = 100\nrequire-plugins = bugbear\n")]);
        assert!(ruff_blocker(&bad).unwrap().contains("require-plugins"));
    }

    #[test]
    fn biome_guard_blocks_eslint_plugins_extends_and_custom_rules() {
        let plugins = fixture("biome_plugins", &[(".eslintrc.json", "{\n  \"plugins\": [\"react\"]\n}\n")]);
        assert!(biome_blocker(&plugins).unwrap().contains("plugins"));
        let extends = fixture("biome_extends", &[(".eslintrc.yml", "extends: airbnb\n")]);
        assert!(biome_blocker(&extends).unwrap().contains("extends"));
        let custom = fixture("biome_custom", &[(".eslintrc.json", "{\n  \"rules\": {\n    \"react/jsx-key\": \"error\"\n  }\n}\n")]);
        assert!(biome_blocker(&custom).unwrap().contains("react/jsx-key"));
    }

    #[test]
    fn biome_guard_allows_plain_flat_config_and_prettier_plugin_blocks() {
        let ok = fixture(
            "biome_flat_ok",
            &[("eslint.config.js", "import js from \"@eslint/js\";\nexport default [js.configs.recommended];\n")],
        );
        assert_eq!(biome_blocker(&ok), None);
        let prettier = fixture("biome_prettier", &[(".prettierrc", "{\"plugins\": [\"prettier-plugin-x\"]}\n")]);
        assert!(biome_blocker(&prettier).unwrap().contains("prettier plugins"));
    }

    #[test]
    fn arm64_guard_skips_known_x86_only_and_checks_unknown_refs() {
        assert!(matches!(
            arm64_job_guard("    steps:\n      - run: docker build --platform=linux/amd64 ."),
            ArmGuard::Skip(_)
        ));
        assert!(matches!(
            arm64_job_guard("    services:\n      db:\n        image: oracle/database:19.3"),
            ArmGuard::Skip(_)
        ));
        assert!(matches!(
            arm64_job_guard("    steps:\n      - uses: vendor/mystery-action@v2"),
            ArmGuard::Check(_)
        ));
    }

    #[test]
    fn arm64_guard_passes_known_arm64_refs() {
        let job = "    container: node:20\n    steps:\n      - uses: actions/checkout@v4\n      - uses: docker/build-push-action@v6 # builds\n";
        assert_eq!(arm64_job_guard(job), ArmGuard::Ok);
    }
}
