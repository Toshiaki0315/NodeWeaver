//! アプリケーションメニュー（Tauri / ネイティブ API との接続のみ）

use tauri::menu::{Menu, MenuEvent};
use tauri::{AppHandle, Manager, Runtime};

/// 未保存の確認を経てから終了する「終了」メニュー項目の ID
const QUIT_ID: &str = "nodeweaver-quit";

/// 既定のメニュー。macOS では「終了」(Cmd+Q) を、ウィンドウを閉じる要求に置き換える。
/// 標準の終了はアプリを即座に終了させ、未保存の変更を確認する機会がないため
pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let menu = Menu::default(app)?;
    #[cfg(target_os = "macos")]
    replace_quit_item(app, &menu)?;
    Ok(menu)
}

#[cfg(target_os = "macos")]
fn replace_quit_item<R: Runtime>(app: &AppHandle<R>, menu: &Menu<R>) -> tauri::Result<()> {
    use tauri::menu::{MenuItem, MenuItemKind};

    let Some(MenuItemKind::Submenu(app_menu)) = menu.items()?.into_iter().next() else {
        return Ok(());
    };
    let Some(MenuItemKind::Predefined(quit)) = app_menu.items()?.pop() else {
        return Ok(());
    };
    let label = quit.text()?;
    app_menu.remove(&quit)?;
    app_menu.append(&MenuItem::with_id(
        app,
        QUIT_ID,
        label,
        true,
        Some("CmdOrCtrl+Q"),
    )?)?;
    Ok(())
}

/// 「終了」が選ばれたら各ウィンドウに閉じる要求を送る（Frontend が未保存なら確認する）。
/// 最後のウィンドウが閉じるとアプリは終了する
pub fn handle_event<R: Runtime>(app: &AppHandle<R>, event: MenuEvent) {
    if event.id() == QUIT_ID {
        for window in app.webview_windows().values() {
            let _ = window.close();
        }
    }
}
