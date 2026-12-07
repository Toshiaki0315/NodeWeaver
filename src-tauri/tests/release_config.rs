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

#[test]
fn declares_the_languages_for_the_menus_macos_adds() {
    // macOS が足すメニュー項目（ウインドウメニューの「タイル」など）は、
    // アプリが対応を宣言した言語でしか表示されない
    let path = format!("{}/Info.plist", env!("CARGO_MANIFEST_DIR"));
    let plist = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let compact: String = plist.split_whitespace().collect();
    assert!(
        compact.contains(
            "<key>CFBundleLocalizations</key><array><string>en</string><string>ja</string></array>"
        ),
        "{plist}"
    );
}
