# NodeWeaver

OPC UA 情報モデル（`NodeSet2.xml`）の設計・可視化・編集を行う macOS（Apple Silicon）向けデスクトップアプリケーション。

## 技術スタック
- **Tauri v2** (Rust + TypeScript / React / Vite)
- **TDD & カバレッジ 90% 以上**: `cargo-llvm-cov` (Rust) / `Vitest` (TypeScript)

## セットアップ
```bash
# 依存関係のインストール
npm install

# Rust カバレッジ計測ツールのインストール（未導入の場合）
cargo install cargo-llvm-cov
```

## ビルドコマンド
```bash
# 開発モードで起動 (ホットリロード)
make dev

# リリースビルドの NodeWeaver.app を作る → src-tauri/target/release/bundle/macos/
make app

# 配布用の .dmg を作る → src-tauri/target/release/bundle/dmg/
make dmg

# 作った NodeWeaver.app の署名を確かめる（make app / make dmg のあとにも自動で実行する）
make verify

# src-tauri/icons/icon.svg を編集したあと、アプリアイコン一式を作り直す
make icon
```

リリース版の NodeWeaver.app はアドホック証明書で署名する（`tauri.conf.json` の `bundle.macOS.signingIdentity` が `"-"`）。Developer ID の証明書や Apple の公証は使わないため、ダウンロードしたアプリを初めて開くときは Gatekeeper の確認が必要になる。

## 開発・テストコマンド
```bash
# アプリ起動 (開発モード)
npm run tauri dev

# Frontend テスト & カバレッジ (90%以上必須)
npm run test:coverage

# Rust テスト & カバレッジ (90%以上必須)
cd src-tauri && cargo llvm-cov --workspace --fail-under-lines 90
```

PR と main への push では、GitHub Actions（`.github/workflows/ci.yml`）が同じ検証を実行する。
- フロントエンド（Ubuntu）: `npm run build`（tsc による型チェック）と `npm run test:coverage`
- Rust（macOS）: `cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo llvm-cov --workspace --fail-under-lines 90`
