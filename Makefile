# NodeWeaver のビルド用コマンド
#   make dev   開発モードで起動する（ホットリロード）
#   make app   リリースビルドの NodeWeaver.app を作る
#   make dmg   配布用の .dmg を作る（NodeWeaver.app も残る）
#   make icon  src-tauri/icons/icon.svg からアプリアイコン一式を作り直す

BUNDLE_DIR := src-tauri/target/release/bundle
ICON_SVG   := src-tauri/icons/icon.svg
ICON_FILES := 32x32.png 128x128.png 128x128@2x.png icon.png icon.icns icon.ico

.DEFAULT_GOAL := help
.PHONY: help dev app dmg icon

help:
	@echo "make dev   開発モードで起動する"
	@echo "make app   $(BUNDLE_DIR)/macos/NodeWeaver.app を作る"
	@echo "make dmg   $(BUNDLE_DIR)/dmg/ に .dmg を作る"
	@echo "make icon  $(ICON_SVG) からアイコン一式を作り直す"

node_modules: package.json package-lock.json
	npm install
	@touch node_modules

dev: node_modules
	npm run tauri dev

app: node_modules
	npm run tauri build -- --bundles app
	@echo "作成: $(BUNDLE_DIR)/macos/NodeWeaver.app"

dmg: node_modules
	npm run tauri build -- --bundles app,dmg
	@echo "作成: $$(ls $(BUNDLE_DIR)/dmg/*.dmg)"

# tauri icon は iOS / Android / Windows ストア用も出力するので、
# ビルド用フォルダ（git 管理外）に作ってから tauri.conf.json が使うものだけをコピーする
ICON_WORK := src-tauri/target/icon-work

icon: node_modules
	@mkdir -p $(ICON_WORK)
	@log=$$(npx tauri icon $(ICON_SVG) -o $(ICON_WORK) 2>&1) || { echo "$$log"; exit 1; }
	@cp $(addprefix $(ICON_WORK)/,$(ICON_FILES)) src-tauri/icons/
	@echo "更新: $(addprefix src-tauri/icons/,$(ICON_FILES))"
