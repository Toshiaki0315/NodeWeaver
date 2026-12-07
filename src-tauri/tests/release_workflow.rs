//! タグの push で、アドホック署名した .dmg を GitHub Releases に公開するワークフローを確かめる

fn workflow() -> String {
    let path = format!(
        "{}/../.github/workflows/release.yml",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn runs_when_a_version_tag_is_pushed() {
    let release = workflow();
    assert!(release.contains("push:\n    tags: ['v*']"), "{release}");
    // リリースを作るためにリポジトリへの書き込み権限が要る
    assert!(release.contains("contents: write"), "{release}");
}

#[test]
fn publishes_a_verified_ad_hoc_signed_dmg_for_the_tagged_version() {
    let release = workflow();
    for step in [
        // タグがアプリのバージョンと一致しなければ公開しない
        r#"test "$GITHUB_REF_NAME" = "v$version""#,
        // make dmg はビルド後に make verify でアドホック署名を確かめる
        "make dmg",
        r#"gh release create "$GITHUB_REF_NAME" src-tauri/target/release/bundle/dmg/*.dmg"#,
    ] {
        assert!(
            release.contains(step),
            "リリースのワークフローに `{step}` がありません"
        );
    }
}
