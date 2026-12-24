use super::*;
use crate::app::{
    DesktopMenuItem, ExportPostmanCollection, exports::suggested_postman_export_filename,
};

#[test]
fn suggested_postman_export_filename_sanitizes_collection_names() {
    assert_eq!(
        suggested_postman_export_filename("Pet Store"),
        "Pet Store.postman_collection.json"
    );
    assert_eq!(
        suggested_postman_export_filename("  a/b:c  "),
        "a-b-c.postman_collection.json"
    );
    assert_eq!(
        suggested_postman_export_filename(" ... "),
        "Collection.postman_collection.json"
    );
}

#[gpui_kit::test]
fn file_menu_offers_postman_export(cx: &mut TestAppContext) {
    cx.update(Theme::init);
    let window = cx.open_window(size(px(900.0), px(640.0)), RestazyApp::new);
    cx.run_until_parked();
    window
        .update(cx, |view, _, _| {
            let definition = view.desktop_menu_definition(DesktopMenu::File);
            let export = definition
                .items
                .iter()
                .find_map(|item| match item {
                    DesktopMenuItem::Action("Export as Postman Collection…", action, _) => {
                        Some(action)
                    }
                    _ => None,
                })
                .expect("File should offer Postman export");
            assert!(export.as_any().is::<ExportPostmanCollection>());
        })
        .expect("test window should remain open");
}

#[gpui_kit::test]
fn postman_export_requires_an_open_collection(cx: &mut TestAppContext) {
    cx.update(Theme::init);
    let window = cx.open_window(size(px(900.0), px(640.0)), RestazyApp::new);
    window
        .update(cx, |view, _, _| view.session_store = None)
        .expect("test window should remain open");
    cx.run_until_parked();

    window
        .update(cx, |_, window, cx| {
            window.dispatch_action(Box::new(ExportPostmanCollection), cx);
        })
        .expect("test window should remain open");
    cx.run_until_parked();

    assert!(!cx.did_prompt_for_new_path());
    window
        .update(cx, |view, _, _| {
            assert!(
                toast_debug(view)
                    .iter()
                    .any(|toast| toast.starts_with("Error: Open a collection before exporting")),
                "toasts={:?}",
                toast_debug(view)
            );
        })
        .expect("test window should remain open");
}

fn item_counts(items: &[restazy_core::CollectionItem]) -> (usize, usize) {
    let mut requests = 0;
    let mut folders = 0;
    for item in items {
        match item {
            restazy_core::CollectionItem::Request(_) => requests += 1,
            restazy_core::CollectionItem::Folder(folder) => {
                folders += 1;
                let (child_requests, child_folders) = item_counts(&folder.items);
                requests += child_requests;
                folders += child_folders;
            }
        }
    }
    (requests, folders)
}

#[gpui_kit::test]
fn postman_export_writes_collection_json_and_refuses_to_overwrite(cx: &mut TestAppContext) {
    cx.update(Theme::init);
    cx.update(bind_platform_hotkeys);
    let window = cx.open_window(size(px(900.0), px(640.0)), RestazyApp::new);
    let fixture = bundled_fixture().canonicalize().unwrap();
    let workspace = restazy_opencollection::load_workspace(&fixture).unwrap();
    let original = workspace.workspace().to_collection();
    window
        .update(cx, |view, _, _| {
            view.session_store = None;
            view.set_workspace(fixture, workspace);
        })
        .expect("test window should remain open");
    cx.run_until_parked();

    let directory = std::env::temp_dir().join(format!(
        "restazy-desktop-export-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&directory).unwrap();
    let destination = directory.join("Pet Store.postman_collection.json");

    window
        .update(cx, |_, window, cx| {
            window.dispatch_action(Box::new(ExportPostmanCollection), cx);
        })
        .expect("test window should remain open");
    cx.run_until_parked();
    assert!(cx.did_prompt_for_new_path());
    cx.simulate_new_path_selection({
        let destination = destination.clone();
        move |_| Some(destination)
    });
    cx.run_until_parked();

    let exported = fs::read_to_string(&destination).expect("export should write the file");
    let document: serde_json::Value =
        serde_json::from_str(&exported).expect("export should be valid JSON");
    assert_eq!(
        document["info"]["schema"],
        "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
    );
    assert_eq!(document["info"]["name"], "Pet Store");
    assert!(
        document["item"]
            .as_array()
            .is_some_and(|items| !items.is_empty()),
        "export should contain collection items"
    );
    let reimported = restazy_postman::inspect_postman_source(&destination)
        .expect("export should be readable as a Postman collection")
        .convert(false)
        .expect("export should import strictly");
    assert_eq!(
        reimported.collection.metadata.name.as_deref(),
        original.metadata.name.as_deref()
    );
    assert_eq!(
        item_counts(&reimported.collection.items),
        item_counts(&original.items),
        "export should preserve every request and folder"
    );
    window
        .update(cx, |view, _, _| {
            assert!(
                toast_debug(view)
                    .iter()
                    .any(|toast| toast.contains("Exported Postman collection to")
                        && (toast.starts_with("Success:") || toast.starts_with("Warning:"))),
                "toasts={:?}",
                toast_debug(view)
            );
        })
        .expect("test window should remain open");

    fs::write(&destination, "existing export").unwrap();
    window
        .update(cx, |_, window, cx| {
            window.dispatch_action(Box::new(ExportPostmanCollection), cx);
        })
        .expect("test window should remain open");
    cx.run_until_parked();
    assert!(cx.did_prompt_for_new_path());
    cx.simulate_new_path_selection({
        let destination = destination.clone();
        move |_| Some(destination)
    });
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(&destination).unwrap(),
        "existing export",
        "an existing destination must never be overwritten"
    );
    window
        .update(cx, |view, _, _| {
            assert!(
                toast_debug(view).iter().any(
                    |toast| toast.starts_with("Error: Could not export the Postman collection")
                ),
                "toasts={:?}",
                toast_debug(view)
            );
        })
        .expect("test window should remain open");
    fs::remove_dir_all(directory).unwrap();
}
