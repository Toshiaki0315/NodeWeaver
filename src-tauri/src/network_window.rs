//! ネットワーク図のウィンドウ。メインウィンドウと同じ NodeSet を、別のウィンドウで図として見る

use tauri::{AppHandle, Manager, Runtime, WebviewUrl, WebviewWindowBuilder, Window, WindowEvent};

/// メインウィンドウのラベル（`tauri.conf.json`）
pub const MAIN_LABEL: &str = "main";
/// ネットワーク図のウィンドウのラベル。Frontend はこのラベルで表示する画面を決める
pub const NETWORK_LABEL: &str = "network";

/// ネットワーク図のウィンドウを開く。すでに開いていれば前に出す
pub fn open<R: Runtime>(app: &AppHandle<R>, title: &str) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(NETWORK_LABEL) {
        let _ = window.unminimize();
        return window.set_focus();
    }
    WebviewWindowBuilder::new(app, NETWORK_LABEL, WebviewUrl::App("index.html".into()))
        .title(title)
        .inner_size(1280.0, 800.0)
        .build()
        .map(|_| ())
}

/// `label` のウィンドウの `event` で、ネットワーク図のウィンドウも閉じるか。
/// メインウィンドウが閉じたら、図だけが残らないようにする
pub fn closes_network_window(label: &str, event: &WindowEvent) -> bool {
    label == MAIN_LABEL && matches!(event, WindowEvent::Destroyed)
}

/// ウィンドウのイベントを受けて、必要ならネットワーク図のウィンドウを閉じる
pub fn handle_window_event<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    if closes_network_window(window.label(), event) {
        if let Some(network) = window.app_handle().get_webview_window(NETWORK_LABEL) {
            let _ = network.destroy();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::test::{mock_builder, mock_context, noop_assets};

    fn app() -> tauri::App<tauri::test::MockRuntime> {
        mock_builder().build(mock_context(noop_assets())).unwrap()
    }

    #[test]
    fn opens_the_window_once_and_reuses_it() {
        let app = app();
        open(app.handle(), "Network View").unwrap();
        assert!(app.get_webview_window(NETWORK_LABEL).is_some());
        // もう一度開いても増えない
        open(app.handle(), "Network View").unwrap();
        assert_eq!(app.webview_windows().len(), 1);
    }

    #[test]
    fn only_the_main_window_takes_the_network_window_with_it() {
        assert!(closes_network_window(MAIN_LABEL, &WindowEvent::Destroyed));
        assert!(!closes_network_window(
            NETWORK_LABEL,
            &WindowEvent::Destroyed
        ));
        assert!(!closes_network_window(
            MAIN_LABEL,
            &WindowEvent::Focused(true)
        ));
    }
}
