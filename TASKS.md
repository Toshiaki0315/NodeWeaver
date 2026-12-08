# TASKS.md - NodeWeaver 開発タスク一覧

## Phase 1: 環境確認とベースライン構築
- [x] `npm install` および `npm run test:coverage` が成功することを確認する
- [x] `cd src-tauri && cargo llvm-cov --workspace --fail-under-lines 90` が成功することを確認する
- [x] `npm run tauri dev` で初期ウィンドウが起動することを確認する

## Phase 2: OPC UA ドメインモデル & NodeSet2.xml パーサ (Rust)
- [x] `NodeId`（NamespaceIndex + Identifier: Numeric / String / Guid / Opaque）の文字列表現パース・フォーマットを TDD で実装する
- [x] `UANode` 共通属性（NodeId, BrowseName, DisplayName, Description, References）と各種ノード型（`UAObject`, `UAVariable`, `UAMethod`, `UAObjectType`, `UAVariableType`, `UADataType`, `UAReferenceType`）のドメインモデルを定義する
- [x] `src-tauri/tests/fixtures/minimal_nodeset2.xml` を用いて、`quick-xml` による `NodeSet2.xml` デシリアライズ（読み込み）を TDD で実装する
- [x] ドメインモデルから `NodeSet2.xml` 形式へのシリアライズ（書き出し）を TDD で実装する
- [x] 基本バリデーション（重複 NodeId 検出、存在しない Reference 先の検出）を TDD で実装する

## Phase 3: Tauri IPC 連携 & 最小 UI (Rust + TypeScript)
- [x] `src-tauri/src/commands/` に XML ファイルを開いてモデル概要・ノード一覧を返すコマンドを実装する
- [x] Frontend にファイル選択ダイアログ連携とノード一覧ツリー表示を TDD で実装する
- [x] ノード選択時に右ペインへ属性（NodeId, BrowseName, DisplayName, References）を表示するコンポーネントを TDD で実装する

## Phase 4: モデル編集・グラフ可視化
- [x] ノードの追加・編集・削除コマンドと Undo/Redo 機能を実装する
- [x] `React Flow` 等を用いたリファレンス関係図の可視化を実装する
- [x] `NodeSet2.xml` の保存機能を実装する

## Phase 5: 実在する情報モデルの無損失な読み書き
- [x] `Models` / `RequiredModel`、`Definition` / `Field`、`Value`、`SymbolicName`、`Documentation`、`Category`、`MethodDeclarationId`、`ReleaseStatus`、`UserAccessLevel`、`Historizing`、`RolePermissions`、複数ロケールの `DisplayName` / `Description` / `InverseName` をドメインモデルに取り込み、書き戻す
- [x] それ以外の未対応の属性・要素（`Extensions`、`UAView`、ルートの名前空間宣言など）を XML のまま保持して書き戻す
- [x] `UA-Nodeset/` 配下の全 NodeSet で失われる内容を集計する `cargo run --example nodeset_survey -- <dir>` を用意する

## Phase 6: 設計作業のための編集機能と仕上げ
- [x] 既存ノード間のリファレンス（HasComponent、Organizes など）を追加・削除できるようにする（Undo/Redo 対応）
- [x] 名前空間 URI を指定して空の NodeSet を新規作成できるようにする
- [x] Variable / VariableType の DataType、ValueRank、AccessLevel、Value などを詳細パネルで表示・編集できるようにする
- [x] UI の仕上げ: バックエンドのエラーメッセージの日本語/英語切り替え、長いファイル名でのツールバーの折り返し修正、ネイティブメニューのテスト追加

## Phase 7: 大きな情報モデルの設計を支える機能
- [x] BrowseName・DisplayName・NodeId でノードを検索・絞り込みし、該当ノードへ移動できるようにする
- [x] ObjectType / VariableType からインスタンスを生成できるようにする（Mandatory な子ノードと HasTypeDefinition を含む、Undo/Redo 対応）
- [x] Method の InputArguments / OutputArguments（引数名・DataType・ValueRank・説明）を表示・編集できるようにする
- [x] DataType の Definition（Structure の Field、Enumeration の値）を表示・編集できるようにする

## Phase 8: 情報モデルの品質と再利用
- [x] 検証を強化し（兄弟ノード間の BrowseName の重複、型の Mandatory な子ノードの欠落、存在しない DataType・型定義の指定など）、問題一覧から該当ノードへ移動できるようにする
- [x] 名前空間 URI とモデル情報（ModelUri・Version・PublicationDate・RequiredModel）を編集できるようにする（Undo/Redo 対応）
- [x] RequiredModel の NodeSet を参照用に読み込み、他の名前空間の型・DataType を選択肢や表示名に使えるようにする（編集・保存の対象にはしない）
- [x] 参照用 NodeSet の ObjectType・VariableType からインスタンスを作れるようにする（上位の型の Mandatory な子ノードも、名前空間番号を直して複製する）
- [x] 子ノードを含むノードの複製と、別の親への移動をできるようにする（Undo/Redo 対応）

## Phase 9: 依存モデルと連携した設計作業
- [x] 参照用 NodeSet の型も使って検証する（外部の型の Mandatory な子ノードの欠落、参照用 NodeSet に無い外部の型・DataType・参照先の指定など）
- [x] 読み込んだ参照用 NodeSet を記憶し、次の起動時に自動で読み込み直す（RequiredModel と照合し、足りない NodeSet を知らせる）
- [x] ツリーで複数のノードを選び、まとめて削除・移動・複製できるようにする（Undo/Redo は一括で 1 回）
- [x] 別の NodeSet からノードを子孫ごと取り込む機能と、選んだ範囲や表を CSV・Markdown で書き出す機能

## Phase 10: 使い勝手と大きなモデルの扱い
- [x] 画面の配置を見直す（ステータスを下部のステータスバーへ移し、ファイル名を常に表示する。狭いウィンドウでもツールバーが崩れないようにする）
- [x] CSV（書き出しと同じ列）からノードを一括作成する（追加前に、追加される内容と問題を一覧で確認できる）
- [x] 開いている NodeSet と別のファイルを比べ、追加・削除・変更されたノードと属性を一覧で示す
- [x] 配列・Structure（ExtensionObject）の Value を編集できるようにし、取り込み時に Value 内の NodeId も読み替える

## Phase 11: 配布と継続的な検証
- [x] リリース版の .app / .dmg をアドホック証明書で署名して作成し、署名を検証する（アプリのバージョンは package.json・Cargo.toml・tauri.conf.json で揃える）
- [x] GitHub Actions で、PR と main への push ごとにテスト・カバレッジ（90% 以上）・clippy・fmt・型チェックを実行する
- [x] タグ（v*）の push で、アドホック署名した .dmg を GitHub Releases に公開する。README にインストール手順（アドホック署名のため初回起動時に必要な操作）とリリース手順を書く

## Phase 12: 編集できる範囲と使いやすさの拡大
- [x] Value 編集の対象を広げる（Optional フィールド・入れ子の Structure・参照用 NodeSet の Structure・列挙型・Structure の配列・多次元配列）
- [x] 数万ノード規模の NodeSet でも、読み込み・ツリー表示・検索・グラフが重くならないようにする
- [x] ツリーでのドラッグ＆ドロップによる移動、コピー＆ペースト（別の NodeSet への貼り付けを含む）、キーボードショートカットを追加する
- [x] アプリ内のヘルプ（ヘルプメニューから開く操作ガイド）とサンプルの NodeSet を用意する

## Phase 13: 設計の見直しと規格への追随
- [x] ノードの NodeId を変更できるようにし、そのノードを指す参照・ParentNodeId・DataType・Alias・Value 内の NodeId なども追随させる。選んだノードを子孫ごと、指定した番号から振り直せるようにする（Undo/Redo 対応）
- [x] ツールバーのボタンを、Mac のメニューバーと同じ構成（ファイル・編集・モデル・ヘルプ）のメニューにまとめる。macOS のメニューバーとウインドウ内のドロップダウンの両方に置き、今使えない項目は灰色にする。macOS が足すメニュー項目も日本語で表示する
- [x] Interface（HasInterface）に対応する（インスタンス生成で Interface の Mandatory な子ノードも作り、検証でも欠落を検出する）
- [x] 「最近使ったファイル」から NodeSet を開けるようにする

## Phase 14: OPC Foundation のツールとの差分を埋める
OPC Foundation の UA NodeSet Editor（Web 版エディタ、CESMII ProfileDesigner 由来）と UA-ModelCompiler にあって、NodeWeaver に無い機能
- [x] ModellingRule（Mandatory / Optional / MandatoryPlaceholder / OptionalPlaceholder）を詳細パネルで選べるようにし、型の IsAbstract、ReferenceType の Symmetric・InverseName も編集できるようにする（Undo/Redo 対応）
- [x] 型の詳細に、上位の型から継承した子ノード（Property・Component・Method）を、どの型から来たか付きで表示する。型の継承関係（HasSubtype）を一覧できる型ライブラリの表示を追加する
- [x] AnalogItemType などの EngineeringUnits（UNECE の単位から検索して選ぶ）と EURange・InstrumentRange を編集できるようにする
- [x] 選んだノードと、それが依存するノードだけを、新しい NodeSet2.xml として書き出す（部分的な NodeSet の書き出し）
- [x] CSV から ObjectType を、その子ノード（Property・Variable・Method）ごと作成する（今の CSV 一括作成はインスタンス向け）
- [x] 検証の項目ごとに、実行するかどうかと重要度（エラー・警告）を選べるようにする
- [x] UA Cloud Library で NodeSet を検索・ダウンロードし、参照用 NodeSet や取り込み元として使えるようにする（API キーは利用者が設定する）
- [x] UA-ModelCompiler 形式の NodeId 一覧 CSV（SymbolicName, 番号, NodeClass）を書き出し、既存の CSV に合わせて NodeId を割り当てられるようにする
- [x] ReleaseStatus（Draft・Deprecated など）で、保存・書き出しに含めるノードを絞り込めるようにする
- [x] DataType の定義から、XSD・JSON Schema を書き出す
- [x] UA-ModelCompiler の入力形式（ModelDesign XML）を読み込み・書き出しできるようにする

## Phase 15: 標準モデルに沿った情報モデル設計の手順を NodeWeaver で完結させる
OPC UA 情報モデルの作成手順（利用目的の整理 → 標準モデルの調査 → 標準適合と自社拡張の切り分け → 設計 → 検証）を進めるうえで、手作業になる・できない箇所
- [x] 型を作るときに継承元（上位の型）を選べるようにし、既存の型の継承元も変更できるようにする（参照用 NodeSet の型や BaseEventType・Enumeration などを含む。Undo/Redo 対応）
- [x] インスタンス生成のときに、Optional・Placeholder のインスタンス宣言を選んで作れるようにする。既存のインスタンスにも、あとから型の Optional な子を追加できるようにする（生成では Mandatory な子だけを作り、作ったインスタンスの詳細パネルの「型のメンバーを追加」で選ぶ）
- [x] AddIn（HasAddIn）に対応する（参照型の選択肢に加え、インスタンス生成・継承メンバーの表示・検証で扱う）
- [x] Object の EventNotifier と Method の Executable を詳細パネルで表示・編集できるようにする（Undo/Redo 対応）
- [x] SymbolicName・ReleaseStatus・Category・Documentation と、2 つ目以降のロケールの DisplayName・Description を編集できるようにする
- [x] MinimumSamplingInterval・WriteMask・AccessRestrictions・RolePermissions をドメインモデルに取り込み、表示・編集できるようにする
- [x] イベントとアラームの設計を支援する（GeneratesEvent・HasEventSource・HasNotifier・HasCondition を張る操作、EventType の作成、AlarmConditionType などのインスタンス生成）
- [x] 検証の項目を増やす（型の宣言とインスタンスの DataType・ValueRank の不一致、Value と DataType の不一致、EURange の Low/High、型の子の ModellingRule の欠落など）
- [x] 基本 NodeSet（Opc.Ua.NodeSet2.xml）を同梱し、参照用 NodeSet を読み込まなくても標準の型を選べるようにする
- [x] 参照用 NodeSet の型とそのメンバーを、型階層から閲覧できるようにする（編集はしない）
- [x] CSV・Markdown の書き出しと CSV からの追加の列を増やす（ValueRank・AccessLevel・ModellingRule・単位・範囲・初期値など）
- [x] 設計書だけに書く項目（担当・更新周期・保持性・エラー条件・検証方法など）をノードごとに記録し、表に書き出せるようにする
- [x] ステートマシン（FiniteStateMachineType の State・Transition）の作成を支援する
- [x] 名前空間メタデータ（NamespaceMetadataType のインスタンス）をモデル情報から作れるようにする

## Phase 16: open62541 などのツールにそのまま渡せる書き出し
open62541 v1.4.14 の Nodeset Compiler・NodeId ヘッダー生成・データ型生成に実際に通して見つかった箇所
- [x] NodeId 一覧 CSV の SymbolicName を、SymbolicName 属性を優先し、C の識別子に使える文字（英数字と `_`）だけにする。名前空間メタデータには SymbolicName（NamespaceMetadata）を付ける
- [x] DataType の定義から、OPC Binary の型辞書（`.bsd`）を書き出す（構造体・省略できるフィールド・配列・Union・列挙型・OptionSet。「書き出し…」の形式に追加）

## Phase 17: ネットワーク図のウインドウ
NodeSet をネットワーク図で可視化する UACanvas の機能を、NodeWeaver から別ウインドウで使えるようにする
- [x] 開いている NodeSet と参照用 NodeSet のノード・参照を、名前空間 URI で突き合わせた 1 つのグラフにまとめる（Rust 側。逆方向の参照は順方向にそろえ、階層参照かどうかを参照型の継承から判定する）
- [x] 「モデル」→「ネットワーク図を開く」で、ネットワーク図のウインドウを開く（すでに開いていれば前面に出す。メインウインドウを閉じたら一緒に閉じる）
- [x] Root フォルダから階層参照をたどって、クリックで展開・折り畳みできる図を表示する（NodeClass ごとの形と色、参照型ごとの線、隠れている子の数、選択したノードとつながるノードの強調、ドラッグでの移動、すべて展開・すべて折り畳む・並べ直す）
- [x] 選んだノードの属性と参照の一覧を表示し、参照の相手や検索で選んだノードを、祖先を展開して図に表示する
- [x] 標準ノード・参照型・NodeClass の日本語名と説明を、日本語表示のときに添える
- [x] メインウインドウでの編集を、ネットワーク図のウインドウを前面に出したときに反映する
- [x] 表示しているノードと参照を PNG に書き出す（画面に入っていない部分も含め、選択による強調は抜く）
