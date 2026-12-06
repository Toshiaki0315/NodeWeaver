//! Dock の「終了」や AppleScript の quit など、アプリ全体への終了要求を未保存の確認につなぐ
//!
//! これらは `-[NSApplication terminate:]` を直接呼ぶが、tao のアプリデリゲートは
//! `applicationShouldTerminate:` を実装しておらず、確認なしで終了してしまう。
//! そこで起動時にデリゲートのクラスへこのメソッドを追加し、判断は [`on_terminate_request`] に任せる。
//! Tauri / tao は最後のウィンドウが閉じたときや `exit` で `terminate:` を呼ばず
//! イベントループを止めて終了するため、取りやめた後の終了がこのメソッドで再び止められることはない

use tauri::{AppHandle, Manager, Runtime};

use crate::commands::AppState;

/// 終了要求への返答（AppKit の `NSApplicationTerminateReply` に対応）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminateReply {
    /// 終了を取りやめる
    Cancel,
    /// そのまま終了する
    Now,
}

impl TerminateReply {
    /// `NSApplicationTerminateReply` の値
    pub fn to_ns(self) -> usize {
        match self {
            TerminateReply::Cancel => 0,
            TerminateReply::Now => 1,
        }
    }
}

/// 終了要求を受けたときの判断。
/// 未保存の変更があれば終了を取りやめ、代わりに各ウィンドウへ閉じる要求を送る
/// （Frontend が確認し、最後のウィンドウが閉じるとアプリは `terminate:` を経ずに終了する）。
/// 確認できるウィンドウがない、または失う変更がなければそのまま終了させる
pub fn on_terminate_request(
    open_windows: usize,
    has_unsaved_changes: bool,
    close_all_windows: impl FnOnce(),
) -> TerminateReply {
    if open_windows > 0 && has_unsaved_changes {
        close_all_windows();
        TerminateReply::Cancel
    } else {
        TerminateReply::Now
    }
}

/// 各ウィンドウに閉じる要求を送る（Frontend が未保存なら確認する）。
/// 閉じる要求はイベントループ経由で後から処理されるため、AppKit のコールバック中に呼んでもよい
pub fn request_close_all_windows<R: Runtime>(app: &AppHandle<R>) {
    for window in app.webview_windows().values() {
        let _ = window.close();
    }
}

/// アプリへの終了要求を [`on_terminate_request`] で判断するようにする（macOS 以外では何もしない）
pub fn install<R: Runtime>(app: &AppHandle<R>) {
    #[cfg(target_os = "macos")]
    {
        let app = app.clone();
        let installed = appkit::install(move || {
            on_terminate_request(
                app.webview_windows().len(),
                app.state::<AppState>().has_unsaved_changes(),
                || request_close_all_windows(&app),
            )
        });
        if let Err(err) = installed {
            eprintln!("NodeWeaver: quit confirmation is not available: {err}");
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}

/// tao のアプリデリゲートに `applicationShouldTerminate:` を追加する Objective-C との接続部分
#[cfg(target_os = "macos")]
mod appkit {
    use std::cell::RefCell;
    use std::panic::{catch_unwind, AssertUnwindSafe};

    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Imp, Sel};
    use objc2::{sel, MainThreadMarker};
    use objc2_app_kit::NSApplication;

    use super::TerminateReply;

    type Handler = Box<dyn Fn() -> TerminateReply>;

    thread_local! {
        /// AppKit のコールバックはメインスレッドで呼ばれるため、メインスレッドだけで保持する
        static HANDLER: RefCell<Option<Handler>> = const { RefCell::new(None) };
    }

    #[derive(Debug, PartialEq, Eq, thiserror::Error)]
    pub enum InstallError {
        #[error("must be called on the main thread")]
        NotMainThread,
        #[error("the application has no delegate")]
        NoDelegate,
        #[error("the application delegate already implements applicationShouldTerminate:")]
        AlreadyImplemented,
    }

    /// `- (NSApplicationTerminateReply)applicationShouldTerminate:(NSApplication *)sender`。
    /// パニックを Objective-C 側へ伝播させず、判断できなければ従来どおり終了させる
    unsafe extern "C-unwind" fn application_should_terminate(
        _this: *mut AnyObject,
        _cmd: Sel,
        _sender: *mut AnyObject,
    ) -> usize {
        catch_unwind(AssertUnwindSafe(|| {
            HANDLER.with_borrow(|handler| handler.as_ref().map(|decide| decide()))
        }))
        .ok()
        .flatten()
        .unwrap_or(TerminateReply::Now)
        .to_ns()
    }

    pub fn install(handler: impl Fn() -> TerminateReply + 'static) -> Result<(), InstallError> {
        let mtm = MainThreadMarker::new().ok_or(InstallError::NotMainThread)?;
        let app = NSApplication::sharedApplication(mtm);
        let delegate = app.delegate().ok_or(InstallError::NoDelegate)?;
        HANDLER.set(Some(Box::new(handler)));

        // SAFETY: `delegate` は生きている Objective-C オブジェクトで、そのクラスへメソッドを追加する。
        // IMP の引数と戻り値は型エンコーディング "Q@:@"（NSUInteger, id, SEL, id）と一致する。
        // `class_addMethod` は既存の実装を置き換えないため、tao が将来実装しても上書きしない
        let added = unsafe {
            let object = Retained::as_ptr(&delegate).cast::<AnyObject>();
            let class = objc2::ffi::object_getClass(object).cast_mut();
            let imp = std::mem::transmute::<
                unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> usize,
                Imp,
            >(application_should_terminate);
            objc2::ffi::class_addMethod(
                class,
                sel!(applicationShouldTerminate:),
                imp,
                c"Q@:@".as_ptr(),
            )
        };
        if !added.as_bool() {
            HANDLER.set(None);
            return Err(InstallError::AlreadyImplemented);
        }
        // AppKit はデリゲートが応答できるメソッドを設定時に調べることがあるため、設定し直して反映させる
        app.setDelegate(Some(&delegate));
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn refuses_to_install_off_the_main_thread() {
            // テストはメインスレッド以外で動く
            let installed = install(|| TerminateReply::Cancel);
            assert_eq!(installed, Err(InstallError::NotMainThread));
            assert_eq!(
                InstallError::NotMainThread.to_string(),
                "must be called on the main thread"
            );
        }

        #[test]
        fn without_a_handler_terminate_proceeds() {
            let reply = unsafe {
                application_should_terminate(
                    std::ptr::null_mut(),
                    sel!(applicationShouldTerminate:),
                    std::ptr::null_mut(),
                )
            };
            assert_eq!(reply, TerminateReply::Now.to_ns());
        }

        #[test]
        fn the_installed_handler_decides_and_a_panic_lets_terminate_proceed() {
            let call = || unsafe {
                application_should_terminate(
                    std::ptr::null_mut(),
                    sel!(applicationShouldTerminate:),
                    std::ptr::null_mut(),
                )
            };
            HANDLER.set(Some(Box::new(|| TerminateReply::Cancel)));
            assert_eq!(call(), TerminateReply::Cancel.to_ns());

            HANDLER.set(Some(Box::new(|| panic!("handler failed"))));
            assert_eq!(call(), TerminateReply::Now.to_ns());
            HANDLER.set(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn replies_match_appkit_terminate_reply_values() {
        // NSApplicationTerminateReply: NSTerminateCancel = 0, NSTerminateNow = 1
        assert_eq!(TerminateReply::Cancel.to_ns(), 0);
        assert_eq!(TerminateReply::Now.to_ns(), 1);
    }

    #[test]
    fn unsaved_changes_cancel_terminate_and_ask_each_window_to_close() {
        let closed = Cell::new(false);
        let reply = on_terminate_request(1, true, || closed.set(true));
        assert_eq!(reply, TerminateReply::Cancel);
        assert!(
            closed.get(),
            "windows get a close request so the user is asked"
        );
    }

    #[test]
    fn without_unsaved_changes_the_app_terminates_at_once() {
        let closed = Cell::new(false);
        let reply = on_terminate_request(2, false, || closed.set(true));
        assert_eq!(reply, TerminateReply::Now);
        assert!(!closed.get());
    }

    #[test]
    fn without_windows_nobody_can_answer_so_the_app_terminates() {
        let closed = Cell::new(false);
        let reply = on_terminate_request(0, true, || closed.set(true));
        assert_eq!(reply, TerminateReply::Now);
        assert!(!closed.get());
    }
}
