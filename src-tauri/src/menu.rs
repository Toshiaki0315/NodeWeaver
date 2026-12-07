//! アプリケーションメニュー（Tauri / ネイティブ API との接続と、言語ごとの表示文字列）

use tauri::menu::{
    AboutMetadata, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu, HELP_SUBMENU_ID,
    WINDOW_SUBMENU_ID,
};
use tauri::{AppHandle, Emitter, Runtime};

/// 未保存の確認を経てから終了する「終了」メニュー項目の ID
pub const QUIT_ID: &str = "nodeweaver-quit";
/// アプリ内のヘルプ（操作ガイド）を開くメニュー項目の ID
pub const HELP_ID: &str = "nodeweaver-help";
/// 同梱のサンプル NodeSet を開くメニュー項目の ID
pub const OPEN_SAMPLE_ID: &str = "nodeweaver-open-sample";
/// Frontend に処理を任せるメニュー項目が選ばれたことを知らせるイベントの名前（値は操作の名前）
pub const MENU_ACTION_EVENT: &str = "menu-action";

/// 指定した言語のメニュー。
/// 「終了」(Cmd+Q) は標準の項目ではなく、ウィンドウを閉じる要求を送る独自の項目にする。
/// 標準の終了はアプリを即座に終了させ、未保存の変更を確認する機会がないため
pub fn build<R: Runtime>(app: &AppHandle<R>, language: Language) -> tauri::Result<Menu<R>> {
    let name = app.package_info().name.clone();
    let labels = menu_labels(language, &name);
    let about = AboutMetadata {
        name: Some(name),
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
    let file_menu = Submenu::with_items(
        app,
        &labels.file,
        true,
        &[&PredefinedMenuItem::close_window(
            app,
            Some(&labels.close_window),
        )?],
    )?;
    let edit_menu = Submenu::with_items(
        app,
        &labels.edit,
        true,
        &[
            &PredefinedMenuItem::undo(app, Some(&labels.undo))?,
            &PredefinedMenuItem::redo(app, Some(&labels.redo))?,
            &separator()?,
            &PredefinedMenuItem::cut(app, Some(&labels.cut))?,
            &PredefinedMenuItem::copy(app, Some(&labels.copy))?,
            &PredefinedMenuItem::paste(app, Some(&labels.paste))?,
            &PredefinedMenuItem::select_all(app, Some(&labels.select_all))?,
        ],
    )?;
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
    let help_menu = Submenu::with_id_and_items(
        app,
        HELP_SUBMENU_ID,
        &labels.help,
        true,
        &[
            &MenuItem::with_id(
                app,
                HELP_ID,
                &labels.help_guide,
                true,
                Some("CmdOrCtrl+Shift+Slash"),
            )?,
            &MenuItem::with_id(app, OPEN_SAMPLE_ID, &labels.open_sample, true, None::<&str>)?,
        ],
    )?;

    Menu::with_items(
        app,
        &[
            &app_menu,
            &file_menu,
            &edit_menu,
            &view_menu,
            &window_menu,
            &help_menu,
        ],
    )
}

/// アプリのメニューを指定した言語のものに差し替える
pub fn apply<R: Runtime>(app: &AppHandle<R>, language: Language) -> tauri::Result<()> {
    app.set_menu(build(app, language)?)?;
    Ok(())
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
    }
}

/// Frontend に処理を任せるメニュー項目の、操作の名前
pub fn frontend_action(id: &str) -> Option<&'static str> {
    match id {
        HELP_ID => Some("help"),
        OPEN_SAMPLE_ID => Some("openSample"),
        _ => None,
    }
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
    pub close_window: String,
    pub edit: String,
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
        close_window: text("ウインドウを閉じる", "Close Window"),
        edit: text("編集", "Edit"),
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

    #[test]
    fn help_menu_items_are_passed_to_the_frontend() {
        assert_eq!(frontend_action(HELP_ID), Some("help"));
        assert_eq!(frontend_action(OPEN_SAMPLE_ID), Some("openSample"));
        assert_eq!(frontend_action(QUIT_ID), None);
        assert_eq!(frontend_action("other"), None);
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
                l.close_window.clone(),
                l.edit.clone(),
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
