//! GitHub Actions の CI が、開発規約（CLAUDE.md）で必須の検証をすべて実行することを確かめる

fn workflow() -> String {
    let path = format!("{}/../.github/workflows/ci.yml", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn runs_on_pull_requests_and_pushes_to_main() {
    let ci = workflow();
    assert!(ci.contains("pull_request:"), "{ci}");
    assert!(ci.contains("push:\n    branches: [main]"), "{ci}");
}

#[test]
fn runs_every_required_check() {
    let ci = workflow();
    for command in [
        // 型チェックとフロントエンドのビルド（Rust のビルドにも dist/ が要る）
        "npm run build",
        "npm run test:coverage",
        "cargo fmt --check",
        "cargo clippy --all-targets -- -D warnings",
        "cargo llvm-cov --workspace --fail-under-lines 90",
    ] {
        assert!(ci.contains(command), "CI に `{command}` がありません");
    }
}
