//! ネイティブメニュー（`menu::build` / `apply` / `handle_event`）を Tauri のモック実行環境で確かめる。
//! macOS のメニューはメインスレッドでしか作れないため、テストハーネスを使わず main から順に実行する

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use nodeweaver_lib::menu::{self, Language, QUIT_ID};
use std::time::Duration;
use tauri::menu::{
    Menu, MenuEvent, MenuId, MenuItemKind, Submenu, HELP_SUBMENU_ID, WINDOW_SUBMENU_ID,
};
use tauri::test::{mock_builder, mock_context, noop_assets, MockRuntime};

use tauri::{App, RunEvent, WebviewWindowBuilder, WindowEvent};

fn app() -> App<MockRuntime> {
    mock_builder()
        .manage(menu::MenuState::default())
        .build(mock_context(noop_assets()))
        .unwrap()
}

fn text(item: &MenuItemKind<MockRuntime>) -> String {
    match item {
        MenuItemKind::Submenu(item) => item.text(),
        MenuItemKind::MenuItem(item) => item.text(),
        MenuItemKind::Predefined(item) => item.text(),
        MenuItemKind::Check(item) => item.text(),
        MenuItemKind::Icon(item) => item.text(),
    }
    .unwrap()
}

fn submenus(menu: &Menu<MockRuntime>) -> Vec<Submenu<MockRuntime>> {
    menu.items()
        .unwrap()
        .into_iter()
        .map(|item| {
            item.as_submenu()
                .expect("top-level items are submenus")
                .clone()
        })
        .collect()
}

fn titles(menu: &Menu<MockRuntime>) -> Vec<String> {
    submenus(menu).iter().map(|m| m.text().unwrap()).collect()
}

fn texts(submenu: &Submenu<MockRuntime>) -> Vec<String> {
    submenu.items().unwrap().iter().map(text).collect()
}

fn builds_the_standard_menus_in_the_chosen_language() {
    let app = app();
    let name = app.package_info().name.clone();

    let menu = menu::build(app.handle(), Language::En).unwrap();
    assert_eq!(
        titles(&menu),
        [
            name.as_str(),
            "File",
            "Edit",
            "Model",
            "View",
            "Window",
            "Help"
        ]
    );
    let menus = submenus(&menu);
    // 最近使ったファイルが無ければ「メニューを消去」だけ
    let recent = menus[1].items().unwrap()[2]
        .as_submenu()
        .expect("Open Recent is a submenu")
        .clone();
    assert_eq!(recent.id(), menu::RECENT_SUBMENU_ID);
    assert_eq!(texts(&recent), ["Clear Menu"]);
    assert_eq!(menus[5].id(), WINDOW_SUBMENU_ID);
    assert_eq!(menus[6].id(), HELP_SUBMENU_ID);
    assert_eq!(
        texts(&menus[1]),
        [
            "New…",
            "Open NodeSet…",
            "Open Recent",
            "",
            "Save",
            "Save As…",
            "",
            "Import nodes…",
            "Export…",
            "Add from CSV…",
            "Open ModelDesign…",
            "",
            "Compare…",
            "",
            "Close Window"
        ]
    );
    // 文字の編集は標準の項目のまま残し、その後にノードの操作を並べる
    assert_eq!(
        texts(&menus[2]),
        [
            "Undo",
            "Redo",
            "",
            "Cut",
            "Copy",
            "Paste",
            "Select All",
            "",
            "Copy Nodes",
            "Paste Nodes",
            "Duplicate Nodes",
            "Delete Nodes",
            "",
            "Find Nodes"
        ]
    );
    assert!(menus[2].items().unwrap()[4]
        .as_predefined_menuitem()
        .is_some());
    assert_eq!(
        texts(&menus[3]),
        [
            "Model info…",
            "Reference NodeSets…",
            "Search UA Cloud Library…",
            "Validation settings…",
            "",
            "Open Network View",
            "",
            "Export NodeId CSV…",
            "Assign NodeIds from CSV…"
        ]
    );
    assert_eq!(
        texts(&menus[6]),
        [format!("{name} Help"), "Open Sample NodeSet".to_string()]
    );

    let menu = menu::build(app.handle(), Language::Ja).unwrap();
    assert_eq!(
        titles(&menu),
        [
            name.as_str(),
            "ファイル",
            "編集",
            "モデル",
            "表示",
            "ウインドウ",
            "ヘルプ"
        ]
    );
    assert_eq!(texts(&submenus(&menu)[4]), ["フルスクリーンにする"]);
}

fn quit_is_our_own_item_with_the_standard_shortcut() {
    let app = app();
    let name = app.package_info().name.clone();
    let menu = menu::build(app.handle(), Language::Ja).unwrap();
    let app_menu = texts(&submenus(&menu)[0]);
    assert_eq!(app_menu.first().unwrap(), &format!("{name} について"));

    let items = submenus(&menu)[0].items().unwrap();
    let quit = items
        .last()
        .unwrap()
        .as_menuitem()
        .expect("quit is a custom item, not the predefined one")
        .clone();
    assert_eq!(quit.id(), QUIT_ID);
    assert_eq!(quit.text().unwrap(), format!("{name} を終了"));
    assert!(quit.is_enabled().unwrap());
}

fn apply_replaces_the_app_menu() {
    let app = app();
    menu::apply(app.handle(), Language::En).unwrap();
    assert_eq!(titles(&app.menu().unwrap())[1], "File");
    menu::apply(app.handle(), Language::Ja).unwrap();
    assert_eq!(titles(&app.menu().unwrap())[1], "ファイル");
}

/// 項目の ID から、そのメニュー項目を探す
fn find_item(menu: &Menu<MockRuntime>, action: &str) -> tauri::menu::MenuItem<MockRuntime> {
    let id = menu::action_id(action);
    submenus(menu)
        .iter()
        .flat_map(|submenu| submenu.items().unwrap())
        .find_map(|item| item.as_menuitem().filter(|i| i.id() == id).cloned())
        .unwrap_or_else(|| panic!("{action} is not in the menu"))
}

/// Frontend から知らされた使える操作をメニューに反映し、言語を切り替えても引き継ぐ
fn greys_out_items_that_cannot_be_used() {
    let app = app();
    menu::apply(app.handle(), Language::En).unwrap();
    let menu = app.menu().unwrap();
    assert!(find_item(&menu, "save").is_enabled().unwrap());
    menu::set_enabled(
        app.handle(),
        &[("save".to_string(), false), ("undo".to_string(), false)]
            .into_iter()
            .collect(),
    )
    .unwrap();
    assert!(!find_item(&menu, "save").is_enabled().unwrap());
    assert!(!find_item(&menu, "undo").is_enabled().unwrap());
    assert!(find_item(&menu, "open").is_enabled().unwrap());

    menu::apply(app.handle(), Language::Ja).unwrap();
    let menu = app.menu().unwrap();
    assert_eq!(find_item(&menu, "save").text().unwrap(), "保存");
    assert!(!find_item(&menu, "save").is_enabled().unwrap());
    assert!(find_item(&menu, "redo").is_enabled().unwrap());
}

/// 「ファイル」の「最近使ったファイルを開く」
fn recent_menu(menu: &Menu<MockRuntime>) -> Submenu<MockRuntime> {
    submenus(menu)[1].items().unwrap()[2]
        .as_submenu()
        .unwrap()
        .clone()
}

/// 最近使ったファイルをファイル名で並べ、選ばれたらそのパスを Frontend に知らせる
fn lists_the_recent_files_and_opens_the_chosen_one() {
    let app = app();
    menu::apply(app.handle(), Language::En).unwrap();
    menu::set_recent_files(app.handle(), vec!["/a/one.xml".into(), "/b/two.xml".into()]).unwrap();
    let recent = recent_menu(&app.menu().unwrap());
    assert_eq!(recent.text().unwrap(), "Open Recent");
    assert_eq!(texts(&recent), ["one.xml", "two.xml", "", "Clear Menu"]);
    assert_eq!(
        recent.items().unwrap()[3].as_menuitem().unwrap().id(),
        &menu::action_id("clearRecent")
    );

    // 言語を切り替えても一覧を引き継ぐ
    menu::apply(app.handle(), Language::Ja).unwrap();
    let recent = recent_menu(&app.menu().unwrap());
    assert_eq!(recent.text().unwrap(), "最近使ったファイルを開く");
    assert_eq!(texts(&recent), ["one.xml", "two.xml", "", "メニューを消去"]);

    let opened = Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = opened.clone();
    tauri::Listener::listen_any(&app, menu::OPEN_RECENT_EVENT, move |event| {
        sink.lock().unwrap().push(event.payload().to_string());
    });
    let item_id = recent.items().unwrap()[1]
        .as_menuitem()
        .unwrap()
        .id()
        .clone();
    menu::handle_event(app.handle(), MenuEvent { id: item_id });
    menu::handle_event(
        app.handle(),
        MenuEvent {
            id: MenuId::new("nodeweaver-recent:7"),
        },
    );
    assert_eq!(*opened.lock().unwrap(), ["\"/b/two.xml\""]);
}

/// 「終了」は各ウィンドウに閉じる要求を送り、最後のウィンドウが閉じるとアプリが終了する
fn quit_asks_every_window_to_close() {
    let app = app();
    for label in ["main", "second"] {
        WebviewWindowBuilder::new(&app, label, Default::default())
            .build()
            .unwrap();
    }
    // ウィンドウが閉じないとイベントループが終わらないため、時間切れで失敗させる
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(10));
        eprintln!("quit_asks_every_window_to_close timed out: the windows were not closed");
        std::process::exit(1);
    });
    let close_requests = Arc::new(AtomicUsize::new(0));
    let counter = close_requests.clone();
    app.run_return(move |handle, event| match event {
        RunEvent::Ready => {
            menu::handle_event(
                handle,
                MenuEvent {
                    id: MenuId::new("other"),
                },
            );
            menu::handle_event(
                handle,
                MenuEvent {
                    id: MenuId::new(QUIT_ID),
                },
            );
        }
        RunEvent::WindowEvent {
            event: WindowEvent::CloseRequested { .. },
            ..
        } => {
            counter.fetch_add(1, Ordering::SeqCst);
        }
        _ => {}
    });
    assert_eq!(close_requests.load(Ordering::SeqCst), 2);
}

fn main() {
    let tests: [(&str, fn()); 6] = [
        (
            "builds_the_standard_menus_in_the_chosen_language",
            builds_the_standard_menus_in_the_chosen_language,
        ),
        (
            "quit_is_our_own_item_with_the_standard_shortcut",
            quit_is_our_own_item_with_the_standard_shortcut,
        ),
        ("apply_replaces_the_app_menu", apply_replaces_the_app_menu),
        (
            "greys_out_items_that_cannot_be_used",
            greys_out_items_that_cannot_be_used,
        ),
        (
            "lists_the_recent_files_and_opens_the_chosen_one",
            lists_the_recent_files_and_opens_the_chosen_one,
        ),
        (
            "quit_asks_every_window_to_close",
            quit_asks_every_window_to_close,
        ),
    ];
    for (name, test) in tests {
        test();
        println!("test {name} ... ok");
    }
    println!("test result: ok. {} passed", tests.len());
}
