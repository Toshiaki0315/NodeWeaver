# AGENTS.md - NodeWeaver 開発規約

## プロジェクト概要
**NodeWeaver** は、OPC UA 情報モデル（NodeSet2.xml）の設計・可視化・編集を行う macOS（Apple Silicon）向けデスクトップアプリケーションです。
リポジトリ: `git@github.com:Toshiaki0315/NodeWeaver.git`

## 技術スタック
- **Framework**: Tauri v2
- **Backend (Core)**: Rust (`quick-xml`, `serde`, `thiserror`)
- **Frontend (UI)**: TypeScript, React 18, Vite
- **Testing & Coverage**:
  - Rust: `cargo test` / `cargo-llvm-cov` (ラインカバレッジ 90% 以上必須)
  - TypeScript: `Vitest` + `@vitest/coverage-v8` + `@testing-library/react` (90% 以上必須)
- **Target OS**: macOS (Apple Silicon)

## 開発プロセス（厳格な TDD）
すべての機能実装およびバグ修正は、以下の TDD サイクルを厳守すること。
1. **Red**: 実装コードを書く前に、必ず失敗するテスト（Rust の `#[test]` または Vitest の `it(...)`）を先に記述し、失敗することを確認する。
2. **Green**: テストを通すための最小限の実装を行う。
3. **Refactor**: 重複を排除し、型安全性・可読性・パフォーマンスを改善する。
4. **Verify Coverage**: 変更完了後、必ずカバレッジ計測を実行し **90% 以上** を満たしていることを確認する。
   - Rust: `cd src-tauri && cargo llvm-cov --workspace --fail-under-lines 90`
   - Frontend: `npm run test:coverage`

## アーキテクチャ方針
- **関心の分離**: OPC UA の仕様ロジック（NodeId 解決、Reference 整合性、バリデーション、NodeSet2.xml のパース/シリアライズ）はすべて Rust 側（`src-tauri/src/domain/` および `src-tauri/src/xml/`）に集約する。
- **薄い IPC 層**: `src-tauri/src/commands/` はフロントエンドからの入力受け取りと Domain 層の呼び出しのみを行う薄い層に保ち、ビジネスロジックを持たせない。
- **Frontend の責務**: UI 表示、ユーザー操作、状態管理に専念し、Tauri IPC 呼び出しは `src/services/tauriClient.ts` に集約してテスト時にモック化できるようにする。

## 開発の進め方
`TASKS.md` に記載されたフェーズ・タスクを上から順に着手し、完了した項目には `[x]` を付けて進捗を管理すること。
