# NodeWeaver

OPC UA 情報モデル（`NodeSet2.xml`）の設計・可視化・編集を行う macOS（Apple Silicon）向けデスクトップアプリケーション。

## インストール
1. [Releases](https://github.com/Toshiaki0315/NodeWeaver/releases) から `NodeWeaver_<バージョン>_aarch64.dmg` をダウンロードする（Apple Silicon 向け）。
2. .dmg を開き、`NodeWeaver.app` を「アプリケーション」フォルダへドラッグする。
3. 初めて開くときは、Gatekeeper の確認を済ませる（下記）。

NodeWeaver はアドホック証明書で署名しており、Apple の公証を受けていない。そのため、ダウンロードしたアプリを初めて開くと「開けません」という警告が出る。次のどちらかで開けるようになる（2 回目以降は確認なしで開ける）。

- **システム設定から許可する**: 警告を「完了」で閉じ、「システム設定」→「プライバシーとセキュリティ」を開く。「セキュリティ」欄の「"NodeWeaver" は開けませんでした」の横にある「このまま開く」をクリックし、確認ダイアログで「このまま開く」を選ぶ。
- **ターミナルで隔離属性を外す**: ダウンロードの印（隔離属性）を外すと、警告なしで開ける。
  ```bash
  xattr -dr com.apple.quarantine /Applications/NodeWeaver.app
  ```

## 使い方
- 操作ガイドは「ヘルプ」→「NodeWeaver ヘルプ」で開く。各部の使い方とキーボードショートカットの一覧がある。
- 「ヘルプ」→「サンプル NodeSet を開く」で、ボイラー設備のサンプル（型・列挙型・Structure・インスタンスを含む）を開いて操作を試せる。
- OPC Foundation のツールと組み合わせて使える: UA Cloud Library の NodeSet の検索・読み込み（「モデル」→「UA Cloud Library で探す…」）、UA-ModelCompiler の ModelDesign XML の読み込み（「ファイル」→「ModelDesign を開く…」）と書き出し、NodeId 一覧 CSV の書き出し・割り当て。
- open62541 などのスタックに渡せる: NodeSet2.xml に加えて、NodeId 一覧 CSV（「モデル」→「NodeId 一覧 CSV を書き出す…」）と、カスタムデータ型の型辞書 `.bsd`（「書き出し…」→「Binary Schema (BSD)」）を書き出せる。open62541 v1.4.14 の Nodeset Compiler・NodeId ヘッダー生成・データ型生成に通ることを確認済み。
- 「モデル」→「ネットワーク図を開く」で、NodeSet と参照用 NodeSet のノードを、折り畳めるネットワーク図として別ウインドウに表示できる（NodeClass ごとの形と色、参照型ごとの線、ノードの検索、選んだノードの属性と参照の一覧、標準ノードの日本語名、PNG への書き出し）。
- OPC UA の基本 NodeSet（v1.05.07）を同梱しているので、AnalogItemType やアラームなどの標準の型を、ファイルを読み込まずに使える。アクセス権（RolePermissions など）、イベントとアラームの参照、ステートマシン、設計メモ、名前空間メタデータ（「モデル」→「モデル情報…」）も編集できる。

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

## リリース手順
バージョンのタグ（`v` + バージョン）を push すると、GitHub Actions（`.github/workflows/release.yml`）が .dmg を作って Releases に公開する。

1. 3 つのファイルのバージョンを揃えて上げる: `package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`（揃っていないとテストが失敗する）。`Cargo.lock` もビルドで更新されるので一緒にコミットする。
2. PR を作り、CI が通ってから main へマージする。
3. main の最新のコミットにタグを付けて push する。
   ```bash
   git switch main && git pull --ff-only
   git tag v0.6.1
   git push origin v0.6.1
   ```
4. Release ワークフローは次のように進む。
   - タグとアプリのバージョンが一致することを確かめる。
   - `make dmg` でアドホック署名した .dmg を作り、署名を検証する。
   - GitHub Releases に、リリースノートを自動生成して公開する。

タグとバージョンが一致しないとき、または署名の検証に失敗したときは、リリースは作られない。
