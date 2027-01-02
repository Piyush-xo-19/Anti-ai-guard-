//! Reviewed, compile-time artifact pins. No participant-supplied catalog or update.
use crate::model::*;
use serde::Deserialize;
use std::sync::OnceLock;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Catalog {
    schema_version: u32,
    pub catalog_version: String,
    pub artifacts: Vec<Pin>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Pin {
    pub tool_id: String,
    pub tool_version: String,
    pub rule_id: String,
    pub rule_version: String,
    /// As Rust calls it.
    os: String,
    architecture: String,
    pub bytes: u64,
    pub sha256: String,
    acquisition_url: String,
    release_url: String,
    approval: String,
}
impl Catalog {
    #[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
    /// The versions for this computer that a program with the name of `tool` can be.
    pub fn pins<'a>(&'a self, tool: &'a str) -> impl Iterator<Item = &'a Pin> {
        let here = |pin: &&Pin| cfg!(target_arch = "x86_64") && pin.os == std::env::consts::OS;
        let pins = self.artifacts.iter().filter(here);
        pins.filter(move |pin| selector_matches(tool, &pin.tool_id))
    }
}
fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 96
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}
fn official_source(p: &Pin) -> bool {
    let (version, windows) = (&p.tool_version, p.os == "windows");
    let file = |on_windows, on_linux| if windows { on_windows } else { on_linux };
    let (download, release) = match p.tool_id.as_str() {
        "codex-cli" => {
            let file = file(
                "codex-x86_64-pc-windows-msvc.exe",
                "codex-x86_64-unknown-linux-musl.tar.gz",
            );
            let releases = "https://github.com/openai/codex/releases";
            (
                format!("{releases}/download/rust-v{version}/{file}"),
                format!("{releases}/tag/rust-v{version}"),
            )
        }
        "claude-code" => {
            let file = file("win32-x64/claude.exe", "linux-x64/claude");
            let release = format!("https://downloads.claude.ai/claude-code-releases/{version}");
            (
                format!("{release}/{file}"),
                format!("{release}/manifest.json"),
            )
        }
        "opencode-v1" if version.starts_with("1.") => {
            let file = file("opencode-windows-x64.zip", "opencode-linux-x64.tar.gz");
            let releases = "https://github.com/anomalyco/opencode/releases";
            (
                format!("{releases}/download/v{version}/{file}"),
                format!("{releases}/tag/v{version}"),
            )
        }
        "opencode-v2" if version.starts_with("2.") => {
            let file = file("opencode-windows-x64.zip", "opencode-linux-x64.tar.gz");
            (
                format!("https://opencode.ai/files/bin/{version}/{file}"),
                "https://opencode.ai/v2/docs/".into(),
            )
        }
        _ => return false,
    };
    p.acquisition_url == download && p.release_url == release
}
fn parse(input: &str) -> Result<Catalog, GapReason> {
    if input.len() > 65536 {
        return Err(GapReason::InvalidMetadata);
    }
    let c: Catalog = serde_json::from_str(input).map_err(|_| GapReason::InvalidMetadata)?;
    if c.schema_version != 2
        || !identifier(&c.catalog_version)
        || c.artifacts.is_empty()
        || c.artifacts.len() > 32
    {
        return Err(GapReason::InvalidMetadata);
    }
    for (index, p) in c.artifacts.iter().enumerate() {
        if !official_source(p)
            || !matches!(p.os.as_str(), "windows" | "linux")
            || p.architecture != "x64"
            || !matches!(
                p.approval.as_str(),
                "diagnostic-closure" | "session-evidence"
            )
            || ![&p.tool_version, &p.rule_id, &p.rule_version]
                .iter()
                .all(|v| identifier(v))
            || p.bytes == 0
            || p.bytes > 512 * 1024 * 1024
            || p.sha256.len() != 64
            || !p
                .sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            || c.artifacts[..index]
                .iter()
                .any(|other| other.rule_id == p.rule_id || other.sha256 == p.sha256)
        {
            return Err(GapReason::InvalidMetadata);
        }
    }
    Ok(c)
}
pub(crate) fn get() -> Result<&'static Catalog, GapReason> {
    static VALUE: OnceLock<Result<Catalog, GapReason>> = OnceLock::new();
    VALUE
        .get_or_init(|| parse(include_str!("../catalog/artifacts.json")))
        .as_ref()
        .map_err(|e| *e)
}
pub(crate) fn public_match(identity: &IdentityAssessment) -> Option<(&'static str, &'static str)> {
    if identity.class != EvidenceClass::Corroborated {
        return None;
    }
    let tool = identity.tool.as_ref()?;
    let rule = identity.rule_match.as_ref()?;
    let catalog = get().ok()?;
    if tool.category != ToolCategory::CodingAssistant
        || rule.approval == RuleApproval::Unreviewed
        || rule.catalog_version != catalog.catalog_version
    {
        return None;
    }
    catalog
        .artifacts
        .iter()
        .find(|p| {
            p.tool_id == tool.id && p.rule_id == rule.rule_id && p.rule_version == rule.rule_version
        })
        .map(|p| (p.rule_id.as_str(), catalog.catalog_version.as_str()))
}
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
pub(crate) fn assessment(pin: &Pin, catalog: &Catalog) -> IdentityAssessment {
    IdentityAssessment {
        tool: Some(ToolIdentity {
            id: pin.tool_id.clone(),
            category: ToolCategory::CodingAssistant,
        }),
        class: EvidenceClass::Corroborated,
        rule_match: Some(RuleMatch {
            catalog_version: catalog.catalog_version.clone(),
            rule_id: pin.rule_id.clone(),
            rule_version: pin.rule_version.clone(),
            approval: match pin.approval.as_str() {
                "session-evidence" => RuleApproval::SessionEvidence,
                _ => RuleApproval::DiagnosticClosure,
            },
        }),
    }
}
fn selector_matches(selected: &str, pin_tool: &str) -> bool {
    selected == pin_tool
        || (selected == "opencode-unknown-generation"
            && matches!(pin_tool, "opencode-v1" | "opencode-v2"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bundled_pins_are_bounded_distinct_and_from_the_named_upstream() {
        assert!(get().is_ok());
        let original = include_str!("../catalog/artifacts.json");
        for invalid in [
            original.replace("https://github.com/openai/", "https://untrusted.invalid/"),
            original.replace("session-evidence", "unreviewed"),
            original.replace("\"linux\"", "\"windows\""),
            original.replace("\"linux\"", "\"plan9\""),
        ] {
            assert!(parse(&invalid).is_err());
        }
        let mut value: serde_json::Value = serde_json::from_str(original).unwrap();
        value["schema_version"] = 1.into();
        assert!(parse(&value.to_string()).is_err());
    }
    /// The maintainer decided on 2026-12-27 that an exact version match counts as proof. That
    /// was about the four versions for Windows. A new pin needs the same decision before it may
    /// suspend a participant.
    #[test]
    fn only_the_rules_that_the_maintainer_approved_are_session_evidence() {
        let catalog = get().unwrap_or_else(|_| panic!("the built-in catalog is valid"));
        let approved = catalog.artifacts.iter();
        let approved = approved.filter(|pin| pin.approval == "session-evidence");
        let rules: Vec<_> = approved.map(|pin| pin.rule_id.as_str()).collect();
        let expected = [
            "codex-win-x64-0.166.0-sha256-v1",
            "claude-win-x64-2.1.316-sha256-v1",
            "opencode-v1-win-x64-1.19.5-sha256-v1",
            "opencode-v2-win-x64-2.2.5-sha256-v1",
        ];
        assert_eq!(rules, expected);
    }
    #[test]
    fn a_program_is_compared_with_the_versions_for_its_system_only() {
        let catalog = get().unwrap_or_else(|_| panic!("the built-in catalog is valid"));
        let here = if cfg!(windows) { "-win-" } else { "-linux-" };
        for (name, tools) in [
            ("codex-cli", vec!["codex-cli"]),
            (
                "opencode-unknown-generation",
                vec!["opencode-v1", "opencode-v2"],
            ),
            ("ollama", vec![]),
        ] {
            let pins: Vec<_> = catalog.pins(name).collect();
            assert!(pins.iter().all(|pin| pin.rule_id.contains(here)));
            let found: Vec<_> = pins.iter().map(|pin| pin.tool_id.as_str()).collect();
            assert_eq!(found, tools);
        }
    }
    #[test]
    fn the_approval_in_the_catalog_reaches_the_assessment() {
        let original = include_str!("../catalog/artifacts.json");
        let lower = original.replace("session-evidence", "diagnostic-closure");
        for (text, expected) in [
            (original, RuleApproval::SessionEvidence),
            (lower.as_str(), RuleApproval::DiagnosticClosure),
        ] {
            let Ok(catalog) = parse(text) else {
                panic!("both approvals are valid");
            };
            let rule = assessment(&catalog.artifacts[0], &catalog).rule_match;
            assert_eq!(rule.unwrap().approval, expected);
        }
    }
    #[test]
    fn pins_cannot_cross_tool_or_generation_boundaries() {
        let original = include_str!("../catalog/artifacts.json");
        for id in ["codex-cli", "claude-code", "opencode-v1", "opencode-v2"] {
            let mut value: serde_json::Value = serde_json::from_str(original).unwrap();
            let pin = value["artifacts"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|p| p["tool_id"] == id)
                .unwrap();
            pin["tool_id"] = "unreviewed-tool".into();
            assert!(parse(&value.to_string()).is_err());
        }
        assert!(selector_matches(
            "opencode-unknown-generation",
            "opencode-v1"
        ));
        assert!(selector_matches(
            "opencode-unknown-generation",
            "opencode-v2"
        ));
        assert!(!selector_matches("opencode-v1", "opencode-v2"));
        assert!(!selector_matches("codex-cli", "claude-code"));
        let mut value: serde_json::Value = serde_json::from_str(original).unwrap();
        let pin = value["artifacts"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|p| p["tool_id"] == "opencode-v2")
            .unwrap();
        pin["tool_version"] = "1.19.5".into();
        assert!(parse(&value.to_string()).is_err());
    }
}
