//! リリース版のビルド設定（署名・バージョン）を確かめる

use serde_json::Value;

fn json(path: &str) -> Value {
    let text = std::fs::read_to_string(format!("{}/{path}", env!("CARGO_MANIFEST_DIR")))
        .unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn signs_the_macos_bundle_ad_hoc() {
    // "-" は codesign のアドホック署名（Developer ID の証明書を使わない）
    let config = json("tauri.conf.json");
    assert_eq!(config["bundle"]["macOS"]["signingIdentity"], "-");
}

#[test]
fn versions_match_across_the_manifests() {
    let version = env!("CARGO_PKG_VERSION");
    assert_eq!(json("tauri.conf.json")["version"], version);
    assert_eq!(json("../package.json")["version"], version);
}
