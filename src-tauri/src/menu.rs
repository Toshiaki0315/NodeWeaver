//! アプリケーションメニュー（Tauri / ネイティブ API との接続と、言語ごとの表示文字列）

use std::collections::HashMap;
use std::sync::Mutex;

use tauri::menu::{
    AboutMetadata, IsMenuItem, Menu, MenuEvent, MenuItem, MenuItemKind, PredefinedMenuItem,
    Submenu, HELP_SUBMENU_ID, WINDOW_SUBMENU_ID,
};
use tauri::{AppHandle, Emitter, Manager, Runtime};

/// 未保存の確認を経てから終了する「終了」メニュー項目の ID
pub const QUIT_ID: &str = "nodeweaver-quit";
/// Frontend の操作を呼ぶメニュー項目の ID の接頭辞（後ろに操作の名前が続く）
const ACTION_ID_PREFIX: &str = "nodeweaver-action:";
/// アプリ内のヘルプ（操作ガイド）を開くメニュー項目の ID
pub const HELP_ID: &str = "nodeweaver-action:help";
/// 同梱のサンプル NodeSet を開くメニュー項目の ID
pub const OPEN_SAMPLE_ID: &str = "nodeweaver-action:openSample";
/// Frontend に処理を任せるメニュー項目が選ばれたことを知らせるイベントの名前（値は操作の名前）
pub const MENU_ACTION_EVENT: &str = "menu-action";
/// 「最近使ったファイルを開く」サブメニューの ID
pub const RECENT_SUBMENU_ID: &str = "nodeweaver-recent";
/// 最近使ったファイルのメニュー項目の ID の接頭辞（後ろに一覧での番号が続く）
const RECENT_ID_PREFIX: &str = "nodeweaver-recent:";
/// 最近使ったファイルが選ばれたことを知らせるイベントの名前（値はファイルのパス）
pub const OPEN_RECENT_EVENT: &str = "menu-open-recent";

/// 指定した言語のメニュー。
/// 「終了」(Cmd+Q) は標準の項目ではなく、ウィンドウを閉じる要求を送る独自の項目にする。
/// 標準の終了はアプリを即座に終了させ、未保存の変更を確認する機会がないため
pub fn build<R: Runtime>(app: &AppHandle<R>, language: Language) -> tauri::Result<Menu<R>> {
    let name = app.package_info().name.clone();
    let labels = menu_labels(language, &name);
    let about = AboutMetadata {
        name: Some(name.clone()),
        version: Some(app.package_info().version.to_string()),
        ..Default::default()
    };
    let separator = || PredefinedMenuItem::separator(app);

    let app_menu = Submenu::with_items(
        app,
        &app.package_info().name,
        true,
        &[
            &PredefinedMenuItem::about(app, Some(&labels.about), Some(about))?,
            &separator()?,
            &PredefinedMenuItem::services(app, Some(&labels.services))?,
            &separator()?,
            &PredefinedMenuItem::hide(app, Some(&labels.hide))?,
            &PredefinedMenuItem::hide_others(app, Some(&labels.hide_others))?,
            &separator()?,
            &MenuItem::with_id(app, QUIT_ID, &labels.quit, true, Some("CmdOrCtrl+Q"))?,
        ],
    )?;
    let state = app.try_state::<MenuState>();
    let actions = |items: &[Option<ActionItem>]| -> tauri::Result<Vec<MenuItemKind<R>>> {
        items
            .iter()
            .map(|item| match item {
                Some(item) => MenuItem::with_id(
                    app,
                    action_id(item.action),
                    action_label(language, &name, item.action),
                    state.as_ref().is_none_or(|s| s.is_enabled(item.action)),
                    item.accelerator,
                )
                .map(MenuItemKind::MenuItem),
                None => separator().map(MenuItemKind::Predefined),
            })
            .collect()
    };
    let submenu = |id: Option<&str>, title: &str, items: Vec<MenuItemKind<R>>| {
        let items: Vec<&dyn IsMenuItem<R>> =
            items.iter().map(|i| i as &dyn IsMenuItem<R>).collect();
        match id {
            Some(id) => Submenu::with_id_and_items(app, id, title, true, &items),
            None => Submenu::with_items(app, title, true, &items),
        }
    };

    // 「NodeSet を開く」の後に「最近使ったファイルを開く」を置く
    let mut recent_items = Vec::new();
    let recent_files = state.as_ref().map(|s| s.recent_files()).unwrap_or_default();
    for (index, path) in recent_files.iter().enumerate() {
        let name = std::path::Path::new(path)
            .file_name()
            .map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned());
        recent_items.push(MenuItemKind::MenuItem(MenuItem::with_id(
            app,
            recent_item_id(index),
            name,
            true,
            None::<&str>,
        )?));
    }
    if !recent_items.is_empty() {
        recent_items.push(MenuItemKind::Predefined(separator()?));
    }
    recent_items.extend(actions(RECENT_ITEMS)?);
    let (opening, rest) = FILE_ITEMS.split_at(2);
    let mut file_items = actions(opening)?;
    file_items.push(MenuItemKind::Submenu(submenu(
        Some(RECENT_SUBMENU_ID),
        &labels.open_recent,
        recent_items,
    )?));
    file_items.extend(actions(rest)?);
    file_items.push(MenuItemKind::Predefined(separator()?));
    file_items.push(MenuItemKind::Predefined(PredefinedMenuItem::close_window(
        app,
        Some(&labels.close_window),
    )?));
    let file_menu = submenu(None, &labels.file, file_items)?;

    // 文字の編集（カット・コピー・ペースト・すべてを選択）は標準の項目のまま、入力欄で使えるようにする
    let mut edit_items = actions(HISTORY_ITEMS)?;
    edit_items.extend([
        MenuItemKind::Predefined(separator()?),
        MenuItemKind::Predefined(PredefinedMenuItem::cut(app, Some(&labels.cut))?),
        MenuItemKind::Predefined(PredefinedMenuItem::copy(app, Some(&labels.copy))?),
        MenuItemKind::Predefined(PredefinedMenuItem::paste(app, Some(&labels.paste))?),
        MenuItemKind::Predefined(PredefinedMenuItem::select_all(
            app,
            Some(&labels.select_all),
        )?),
        MenuItemKind::Predefined(separator()?),
    ]);
    edit_items.extend(actions(NODE_ITEMS)?);
    let edit_menu = submenu(None, &labels.edit, edit_items)?;
    let model_menu = submenu(None, &labels.model, actions(MODEL_ITEMS)?)?;
    let view_menu = Submenu::with_items(
        app,
        &labels.view,
        true,
        &[&PredefinedMenuItem::fullscreen(
            app,
            Some(&labels.fullscreen),
        )?],
    )?;
    let window_menu = Submenu::with_id_and_items(
        app,
        WINDOW_SUBMENU_ID,
        &labels.window,
        true,
        &[
            &PredefinedMenuItem::minimize(app, Some(&labels.minimize))?,
            &PredefinedMenuItem::maximize(app, Some(&labels.maximize))?,
            &separator()?,
            &PredefinedMenuItem::close_window(app, Some(&labels.close_window))?,
        ],
    )?;
    let help_menu = submenu(Some(HELP_SUBMENU_ID), &labels.help, actions(HELP_ITEMS)?)?;

    Menu::with_items(
        app,
        &[
            &app_menu,
            &file_menu,
            &edit_menu,
            &model_menu,
            &view_menu,
            &window_menu,
            &help_menu,
        ],
    )
}

/// アプリのメニューを指定した言語のものに差し替える
pub fn apply<R: Runtime>(app: &AppHandle<R>, language: Language) -> tauri::Result<()> {
    if let Some(state) = app.try_state::<MenuState>() {
        state.set_language(language);
    }
    app.set_menu(build(app, language)?)?;
    Ok(())
}

/// 「最近使ったファイルを開く」の一覧を差し替える（新しい順のパス）
pub fn set_recent_files<R: Runtime>(app: &AppHandle<R>, paths: Vec<String>) -> tauri::Result<()> {
    let Some(state) = app.try_state::<MenuState>() else {
        return Ok(());
    };
    state.set_recent_files(paths);
    apply(app, state.language())
}

/// 一覧での番号 `index` の、最近使ったファイルのメニュー項目の ID
pub fn recent_item_id(index: usize) -> String {
    format!("{RECENT_ID_PREFIX}{index}")
}

/// 最近使ったファイルのメニュー項目の、一覧での番号
pub fn recent_index(id: &str) -> Option<usize> {
    id.strip_prefix(RECENT_ID_PREFIX)?.parse().ok()
}

/// Frontend から知らされた、使える操作と使えない操作をメニューに反映する
pub fn set_enabled<R: Runtime>(
    app: &AppHandle<R>,
    enabled: &HashMap<String, bool>,
) -> tauri::Result<()> {
    if let Some(state) = app.try_state::<MenuState>() {
        state.update(enabled);
    }
    let Some(menu) = app.menu() else {
        return Ok(());
    };
    let items = menu.items()?;
    for (action, on) in enabled {
        if let Some(item) = find_item(&items, &action_id(action))? {
            item.set_enabled(*on)?;
        }
    }
    Ok(())
}

/// サブメニューの中も探して、`id` のメニュー項目を返す
fn find_item<R: Runtime>(
    items: &[MenuItemKind<R>],
    id: &str,
) -> tauri::Result<Option<MenuItem<R>>> {
    for item in items {
        match item {
            MenuItemKind::MenuItem(menu_item) if menu_item.id() == id => {
                return Ok(Some(menu_item.clone()));
            }
            MenuItemKind::Submenu(submenu) => {
                if let Some(found) = find_item(&submenu.items()?, id)? {
                    return Ok(Some(found));
                }
            }
            _ => {}
        }
    }
    Ok(None)
}

/// 「終了」が選ばれたら各ウィンドウに閉じる要求を送る（Frontend が未保存なら確認する）。
/// 最後のウィンドウが閉じるとアプリは終了する
/// ヘルプやサンプルを開く項目は Frontend に知らせる
pub fn handle_event<R: Runtime>(app: &AppHandle<R>, event: MenuEvent) {
    let id = event.id().as_ref();
    if id == QUIT_ID {
        crate::quit_guard::request_close_all_windows(app);
    } else if let Some(action) = frontend_action(id) {
        let _ = app.emit(MENU_ACTION_EVENT, action);
    } else if let Some(index) = recent_index(id) {
        let path = app
            .try_state::<MenuState>()
            .and_then(|state| state.recent_file(index));
        if let Some(path) = path {
            let _ = app.emit(OPEN_RECENT_EVENT, path);
        }
    }
}

/// Frontend に処理を任せるメニュー項目の、操作の名前
pub fn frontend_action(id: &str) -> Option<&'static str> {
    let action = id.strip_prefix(ACTION_ID_PREFIX)?;
    ACTIONS.iter().copied().find(|known| *known == action)
}

/// Frontend の操作を呼ぶメニュー項目
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionItem {
    /// Frontend の操作の名前（`menu-action` イベントの値）
    pub action: &'static str,
    pub accelerator: Option<&'static str>,
}

const fn item(action: &'static str, accelerator: Option<&'static str>) -> Option<ActionItem> {
    Some(ActionItem {
        action,
        accelerator,
    })
}

/// 「ファイル」メニューの項目（`None` は区切り線）
pub const FILE_ITEMS: &[Option<ActionItem>] = &[
    item("new", Some("CmdOrCtrl+N")),
    item("open", Some("CmdOrCtrl+O")),
    None,
    item("save", Some("CmdOrCtrl+S")),
    item("saveAs", Some("CmdOrCtrl+Shift+S")),
    None,
    item("importNodes", None),
    item("exportNodes", None),
    item("addFromCsv", None),
    item("openModelDesign", None),
    None,
    item("compare", None),
];
/// 「編集」メニューの先頭（取り消し・やり直し）
pub const HISTORY_ITEMS: &[Option<ActionItem>] = &[
    item("undo", Some("CmdOrCtrl+Z")),
    item("redo", Some("CmdOrCtrl+Shift+Z")),
];
/// 「編集」メニューの、文字の編集の後に続くノードの操作。
/// ⌘C・⌘V・Delete は入力欄の文字の編集に使うので、ここには割り当てない（ツリーでは Frontend が受け取る）
pub const NODE_ITEMS: &[Option<ActionItem>] = &[
    item("copyNodes", None),
    item("pasteNodes", None),
    item("duplicate", Some("CmdOrCtrl+D")),
    item("remove", None),
    None,
    item("search", Some("CmdOrCtrl+F")),
];
/// 「モデル」メニューの項目
pub const MODEL_ITEMS: &[Option<ActionItem>] = &[
    item("modelInfo", None),
    item("referenceNodeSets", None),
    item("cloudLibrary", None),
    item("validationOptions", None),
    None,
    item("networkView", None),
    None,
    item("exportNodeIds", None),
    item("assignNodeIds", None),
];
/// 「最近使ったファイルを開く」の、ファイルの一覧の後の項目
pub const RECENT_ITEMS: &[Option<ActionItem>] = &[item("clearRecent", None)];
/// 「ヘルプ」メニューの項目
pub const HELP_ITEMS: &[Option<ActionItem>] = &[
    item("help", Some("CmdOrCtrl+Shift+Slash")),
    item("openSample", None),
];

/// Frontend に処理を任せる操作の名前
pub const ACTIONS: &[&str] = &[
    "new",
    "open",
    "save",
    "saveAs",
    "importNodes",
    "exportNodes",
    "addFromCsv",
    "openModelDesign",
    "compare",
    "undo",
    "redo",
    "copyNodes",
    "pasteNodes",
    "duplicate",
    "remove",
    "search",
    "modelInfo",
    "referenceNodeSets",
    "cloudLibrary",
    "validationOptions",
    "networkView",
    "exportNodeIds",
    "assignNodeIds",
    "help",
    "openSample",
    "clearRecent",
];

/// 操作のメニュー項目の ID
pub fn action_id(action: &str) -> String {
    format!("{ACTION_ID_PREFIX}{action}")
}

/// メニュー項目に表示する操作の名前（ウインドウ内のメニューと同じ表記）
pub fn action_label(language: Language, app_name: &str, action: &str) -> String {
    let (ja, en) = match action {
        "new" => ("新規作成…", "New…"),
        "open" => ("NodeSet を開く…", "Open NodeSet…"),
        "save" => ("保存", "Save"),
        "saveAs" => ("別名で保存…", "Save As…"),
        "importNodes" => ("取り込み…", "Import nodes…"),
        "exportNodes" => ("書き出し…", "Export…"),
        "addFromCsv" => ("CSV から追加…", "Add from CSV…"),
        "openModelDesign" => ("ModelDesign を開く…", "Open ModelDesign…"),
        "compare" => ("比較…", "Compare…"),
        "undo" => ("取り消す", "Undo"),
        "redo" => ("やり直す", "Redo"),
        "copyNodes" => ("ノードをコピー", "Copy Nodes"),
        "pasteNodes" => ("ノードを貼り付け", "Paste Nodes"),
        "duplicate" => ("ノードを複製", "Duplicate Nodes"),
        "remove" => ("ノードを削除", "Delete Nodes"),
        "search" => ("ノードを検索", "Find Nodes"),
        "modelInfo" => ("モデル情報…", "Model info…"),
        "referenceNodeSets" => ("参照 NodeSet…", "Reference NodeSets…"),
        "cloudLibrary" => ("UA Cloud Library で探す…", "Search UA Cloud Library…"),
        "validationOptions" => ("検証の設定…", "Validation settings…"),
        "networkView" => ("ネットワーク図を開く", "Open Network View"),
        "exportNodeIds" => ("NodeId 一覧 CSV を書き出す…", "Export NodeId CSV…"),
        "assignNodeIds" => ("NodeId 一覧 CSV に合わせる…", "Assign NodeIds from CSV…"),
        "help" => {
            return match language {
                Language::Ja => format!("{app_name} ヘルプ"),
                Language::En => format!("{app_name} Help"),
            }
        }
        "openSample" => ("サンプル NodeSet を開く", "Open Sample NodeSet"),
        "clearRecent" => ("メニューを消去", "Clear Menu"),
        _ => ("", ""),
    };
    match language {
        Language::Ja => ja.to_string(),
        Language::En => en.to_string(),
    }
}

/// メニューを作り直しても引き継ぐ状態（使える操作と使えない操作、最近使ったファイル、表示言語）
#[derive(Debug, Default)]
pub struct MenuState {
    enabled: Mutex<HashMap<String, bool>>,
    recent_files: Mutex<Vec<String>>,
    language: Mutex<Language>,
}

impl MenuState {
    /// 知らされていない操作は使えるものとする
    pub fn is_enabled(&self, action: &str) -> bool {
        lock(&self.enabled).get(action).copied().unwrap_or(true)
    }

    pub fn update(&self, enabled: &HashMap<String, bool>) {
        lock(&self.enabled).extend(enabled.iter().map(|(action, on)| (action.clone(), *on)));
    }

    /// 最近使ったファイル（新しい順のパス）
    pub fn recent_files(&self) -> Vec<String> {
        lock(&self.recent_files).clone()
    }

    /// 一覧での番号 `index` の、最近使ったファイル
    pub fn recent_file(&self, index: usize) -> Option<String> {
        lock(&self.recent_files).get(index).cloned()
    }

    pub fn set_recent_files(&self, paths: Vec<String>) {
        *lock(&self.recent_files) = paths;
    }

    pub fn language(&self) -> Language {
        *lock(&self.language)
    }

    pub fn set_language(&self, language: Language) {
        *lock(&self.language) = language;
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// UI の表示言語
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Ja,
    En,
}

/// メニューに表示する文字列
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuLabels {
    pub about: String,
    pub services: String,
    pub hide: String,
    pub hide_others: String,
    pub quit: String,
    pub file: String,
    pub open_recent: String,
    pub close_window: String,
    pub edit: String,
    pub model: String,
    pub undo: String,
    pub redo: String,
    pub cut: String,
    pub copy: String,
    pub paste: String,
    pub select_all: String,
    pub view: String,
    pub fullscreen: String,
    pub window: String,
    pub minimize: String,
    pub maximize: String,
    pub help: String,
    pub help_guide: String,
    pub open_sample: String,
}

/// 言語ごとのメニュー文字列（日本語は macOS 標準の表記に合わせる）
pub fn menu_labels(language: Language, app_name: &str) -> MenuLabels {
    let text = |ja: &str, en: &str| match language {
        Language::Ja => ja.to_string(),
        Language::En => en.to_string(),
    };
    MenuLabels {
        about: text(
            &format!("{app_name} について"),
            &format!("About {app_name}"),
        ),
        services: text("サービス", "Services"),
        hide: text(&format!("{app_name} を隠す"), &format!("Hide {app_name}")),
        hide_others: text("ほかを隠す", "Hide Others"),
        quit: text(&format!("{app_name} を終了"), &format!("Quit {app_name}")),
        file: text("ファイル", "File"),
        open_recent: text("最近使ったファイルを開く", "Open Recent"),
        close_window: text("ウインドウを閉じる", "Close Window"),
        edit: text("編集", "Edit"),
        model: text("モデル", "Model"),
        undo: text("取り消す", "Undo"),
        redo: text("やり直す", "Redo"),
        cut: text("カット", "Cut"),
        copy: text("コピー", "Copy"),
        paste: text("ペースト", "Paste"),
        select_all: text("すべてを選択", "Select All"),
        view: text("表示", "View"),
        fullscreen: text("フルスクリーンにする", "Enter Full Screen"),
        window: text("ウインドウ", "Window"),
        minimize: text("しまう", "Minimize"),
        maximize: text("拡大/縮小", "Zoom"),
        help: text("ヘルプ", "Help"),
        help_guide: text(&format!("{app_name} ヘルプ"), &format!("{app_name} Help")),
        open_sample: text("サンプル NodeSet を開く", "Open Sample NodeSet"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn japanese_is_the_default_language() {
        assert_eq!(Language::default(), Language::Ja);
    }

    #[test]
    fn language_is_given_as_a_lowercase_code() {
        let parse = |code: &str| serde_json::from_value::<Language>(serde_json::json!(code));
        assert_eq!(parse("ja").unwrap(), Language::Ja);
        assert_eq!(parse("en").unwrap(), Language::En);
        assert!(parse("fr").is_err());
    }

    #[test]
    fn japanese_labels_follow_macos_wording() {
        let labels = menu_labels(Language::Ja, "NodeWeaver");
        assert_eq!(labels.about, "NodeWeaver について");
        assert_eq!(labels.hide, "NodeWeaver を隠す");
        assert_eq!(labels.quit, "NodeWeaver を終了");
        assert_eq!(labels.file, "ファイル");
        assert_eq!(labels.edit, "編集");
        assert_eq!(labels.undo, "取り消す");
        assert_eq!(labels.select_all, "すべてを選択");
        assert_eq!(labels.window, "ウインドウ");
        assert_eq!(labels.help, "ヘルプ");
        assert_eq!(labels.help_guide, "NodeWeaver ヘルプ");
        assert_eq!(labels.open_sample, "サンプル NodeSet を開く");
    }

    #[test]
    fn english_labels_match_the_standard_menu() {
        let labels = menu_labels(Language::En, "NodeWeaver");
        assert_eq!(labels.about, "About NodeWeaver");
        assert_eq!(labels.hide, "Hide NodeWeaver");
        assert_eq!(labels.quit, "Quit NodeWeaver");
        assert_eq!(labels.file, "File");
        assert_eq!(labels.close_window, "Close Window");
        assert_eq!(labels.fullscreen, "Enter Full Screen");
        assert_eq!(labels.help, "Help");
        assert_eq!(labels.help_guide, "NodeWeaver Help");
        assert_eq!(labels.open_sample, "Open Sample NodeSet");
    }

    /// メニューの項目を「操作 (ショートカット)」の文字列にする（区切り線は "-"）
    fn describe(items: &[Option<ActionItem>]) -> Vec<String> {
        items
            .iter()
            .map(|item| match item {
                Some(ActionItem {
                    action,
                    accelerator: Some(key),
                }) => format!("{action} ({key})"),
                Some(ActionItem { action, .. }) => action.to_string(),
                None => "-".to_string(),
            })
            .collect()
    }

    #[test]
    fn groups_the_operations_like_a_mac_menu_bar() {
        assert_eq!(
            describe(FILE_ITEMS),
            [
                "new (CmdOrCtrl+N)",
                "open (CmdOrCtrl+O)",
                "-",
                "save (CmdOrCtrl+S)",
                "saveAs (CmdOrCtrl+Shift+S)",
                "-",
                "importNodes",
                "exportNodes",
                "addFromCsv",
                "openModelDesign",
                "-",
                "compare",
            ]
        );
        assert_eq!(
            describe(HISTORY_ITEMS),
            ["undo (CmdOrCtrl+Z)", "redo (CmdOrCtrl+Shift+Z)"]
        );
        // ⌘C・⌘V・Delete は文字の編集に使うので、ノードの操作には割り当てない
        assert_eq!(
            describe(NODE_ITEMS),
            [
                "copyNodes",
                "pasteNodes",
                "duplicate (CmdOrCtrl+D)",
                "remove",
                "-",
                "search (CmdOrCtrl+F)",
            ]
        );
        assert_eq!(
            describe(MODEL_ITEMS),
            [
                "modelInfo",
                "referenceNodeSets",
                "cloudLibrary",
                "validationOptions",
                "-",
                "networkView",
                "-",
                "exportNodeIds",
                "assignNodeIds"
            ]
        );
        // 「最近使ったファイルを開く」の、ファイルの一覧の後の項目
        assert_eq!(describe(RECENT_ITEMS), ["clearRecent"]);
        assert_eq!(
            describe(HELP_ITEMS),
            ["help (CmdOrCtrl+Shift+Slash)", "openSample"]
        );
    }

    #[test]
    fn menu_items_are_passed_to_the_frontend() {
        assert_eq!(frontend_action(HELP_ID), Some("help"));
        assert_eq!(frontend_action(OPEN_SAMPLE_ID), Some("openSample"));
        for action in ACTIONS {
            assert_eq!(frontend_action(&action_id(action)), Some(*action));
        }
        assert_eq!(frontend_action(&action_id("unknown")), None);
        assert_eq!(frontend_action(QUIT_ID), None);
        assert_eq!(frontend_action("other"), None);
    }

    #[test]
    fn every_action_is_in_a_menu_once() {
        let mut listed: Vec<&str> = [
            FILE_ITEMS,
            HISTORY_ITEMS,
            NODE_ITEMS,
            MODEL_ITEMS,
            HELP_ITEMS,
            RECENT_ITEMS,
        ]
        .iter()
        .flat_map(|items| items.iter().flatten().map(|item| item.action))
        .collect();
        listed.sort_unstable();
        let mut actions = ACTIONS.to_vec();
        actions.sort_unstable();
        assert_eq!(listed, actions);
    }

    #[test]
    fn names_each_action_in_both_languages() {
        assert_eq!(
            action_label(Language::Ja, "NodeWeaver", "saveAs"),
            "別名で保存…"
        );
        assert_eq!(
            action_label(Language::En, "NodeWeaver", "saveAs"),
            "Save As…"
        );
        assert_eq!(
            action_label(Language::Ja, "NodeWeaver", "copyNodes"),
            "ノードをコピー"
        );
        assert_eq!(
            action_label(Language::En, "NodeWeaver", "copyNodes"),
            "Copy Nodes"
        );
        assert_eq!(
            action_label(Language::Ja, "NodeWeaver", "help"),
            "NodeWeaver ヘルプ"
        );
        assert_eq!(
            action_label(Language::Ja, "NodeWeaver", "validationOptions"),
            "検証の設定…"
        );
        assert_eq!(
            action_label(Language::Ja, "NodeWeaver", "assignNodeIds"),
            "NodeId 一覧 CSV に合わせる…"
        );
        let mut seen = std::collections::HashSet::new();
        for action in ACTIONS {
            let ja = action_label(Language::Ja, "NodeWeaver", action);
            let en = action_label(Language::En, "NodeWeaver", action);
            assert!(!ja.is_empty() && !en.is_empty(), "{action} has no label");
            assert_ne!(ja, en, "{action} has no Japanese label");
            assert!(seen.insert(en), "{action} shares its label");
        }
        assert_eq!(menu_labels(Language::Ja, "NodeWeaver").model, "モデル");
        assert_eq!(menu_labels(Language::En, "NodeWeaver").model, "Model");
    }

    #[test]
    fn remembers_which_items_can_be_used() {
        let state = MenuState::default();
        assert!(state.is_enabled("save"));
        state.update(&HashMap::from([
            ("save".to_string(), false),
            ("undo".to_string(), true),
        ]));
        state.update(&HashMap::from([("redo".to_string(), false)]));
        assert!(!state.is_enabled("save"));
        assert!(state.is_enabled("undo"));
        assert!(!state.is_enabled("redo"));
        assert!(state.is_enabled("open"));
    }

    #[test]
    fn recent_file_items_are_numbered() {
        assert_eq!(recent_item_id(2), "nodeweaver-recent:2");
        assert_eq!(recent_index(&recent_item_id(0)), Some(0));
        assert_eq!(recent_index(&recent_item_id(9)), Some(9));
        assert_eq!(recent_index("nodeweaver-recent:x"), None);
        assert_eq!(recent_index(QUIT_ID), None);
        assert_eq!(recent_index(&action_id("clearRecent")), None);
    }

    #[test]
    fn remembers_the_recent_files_and_the_language() {
        let state = MenuState::default();
        assert!(state.recent_files().is_empty());
        assert_eq!(state.language(), Language::Ja);
        state.set_recent_files(vec!["/a/one.xml".into(), "/b/two.xml".into()]);
        state.set_language(Language::En);
        assert_eq!(state.recent_files(), ["/a/one.xml", "/b/two.xml"]);
        assert_eq!(state.language(), Language::En);
        // 一覧に無い番号のファイルは無い
        assert_eq!(state.recent_file(1).as_deref(), Some("/b/two.xml"));
        assert_eq!(state.recent_file(2), None);
    }

    #[test]
    fn every_label_is_translated() {
        let ja = menu_labels(Language::Ja, "NodeWeaver");
        let en = menu_labels(Language::En, "NodeWeaver");
        let fields = |l: &MenuLabels| {
            [
                l.about.clone(),
                l.services.clone(),
                l.hide.clone(),
                l.hide_others.clone(),
                l.quit.clone(),
                l.file.clone(),
                l.open_recent.clone(),
                l.close_window.clone(),
                l.edit.clone(),
                l.model.clone(),
                l.undo.clone(),
                l.redo.clone(),
                l.cut.clone(),
                l.copy.clone(),
                l.paste.clone(),
                l.select_all.clone(),
                l.view.clone(),
                l.fullscreen.clone(),
                l.window.clone(),
                l.minimize.clone(),
                l.maximize.clone(),
                l.help.clone(),
                l.help_guide.clone(),
                l.open_sample.clone(),
            ]
        };
        for (ja, en) in fields(&ja).iter().zip(fields(&en).iter()) {
            assert!(!ja.is_empty() && !en.is_empty());
            assert_ne!(ja, en, "{en} has no Japanese translation");
        }
    }
}
