use std::path::Path;

fn read(rel: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../plugin")
        .join(rel);
    // Windows checkouts may convert line endings; compare on LF.
    std::fs::read_to_string(&p)
        .unwrap_or_else(|e| panic!("{}: {e}", p.display()))
        .replace("\r\n", "\n")
}

#[test]
fn plugin_manifests_are_valid_and_wired_to_the_cli() {
    // SUI-SPEC-PLUGIN
    let manifest: serde_json::Value =
        serde_json::from_str(&read(".claude-plugin/plugin.json")).unwrap();
    assert_eq!(manifest["name"], "safeui");
    let hooks = read("hooks/hooks.json");
    assert!(serde_json::from_str::<serde_json::Value>(&hooks).is_ok());
    assert!(hooks.contains("safeui hook"));
    let mcp: serde_json::Value = serde_json::from_str(&read(".mcp.json")).unwrap();
    assert_eq!(mcp["mcpServers"]["safeui"]["args"][0], "mcp");
    assert!(read("skills/safeui-repair/SKILL.md").starts_with("---\nname: safeui-repair"));
    assert!(read("commands/safeui-check.md").contains("safeui check"));
}
