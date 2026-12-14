use super::*;
use gpui_kit::Entity;
use gpui_kit::base::input::EditorState;
use restazy_core::{
    Body, FormField, MultipartPartKind, MultipartValue, RawBody, RawBodyKind, RequestBody,
    RequestKind,
};

const COMPACT_XML: &str = "<root><item id=\"1\">text</item><empty/></root>";
const PRETTY_XML: &str = "<root>\n  <item id=\"1\">text</item>\n  <empty/>\n</root>";

fn body_window(
    cx: &mut TestAppContext,
    suffix: &str,
    body: Option<RequestBody>,
) -> (gpui_kit::WindowHandle<RestazyApp>, restazy_core::RequestKey) {
    cx.update(Theme::init);
    cx.update(bind_platform_hotkeys);
    let path = writable_structure_fixture(suffix);
    let mut workspace = restazy_opencollection::load_workspace(&path).unwrap();
    let key = workspace.requests()[0].key();
    workspace.request_mut(key).unwrap().kind = RequestKind::Http { body };
    let window = cx.open_window(size(px(900.0), px(800.0)), RestazyApp::new);
    window
        .update(cx, |view, _, cx| {
            view.session_store = None;
            view.set_workspace(path, workspace);
            view.select_request(key, cx);
            view.request_editor.set_section(key, EditorSection::Body);
        })
        .unwrap();
    cx.run_until_parked();
    (window, key)
}

fn xml_body_window(
    cx: &mut TestAppContext,
    suffix: &str,
) -> (gpui_kit::WindowHandle<RestazyApp>, restazy_core::RequestKey) {
    body_window(
        cx,
        suffix,
        Some(RequestBody::Single(Body::Raw(RawBody {
            kind: RawBodyKind::Xml,
            data: COMPACT_XML.to_owned(),
        }))),
    )
}

fn body_data(view: &RestazyApp, key: restazy_core::RequestKey) -> String {
    view.loaded_workspace
        .as_ref()
        .and_then(|loaded| loaded.workspace().request(key))
        .and_then(|request| match request.http_body() {
            Some(RequestBody::Single(Body::Raw(raw))) => Some(raw.data.clone()),
            _ => None,
        })
        .expect("request has a raw body")
}

fn body_editor(
    view: &RestazyApp,
    key: restazy_core::RequestKey,
    cx: &gpui_kit::App,
) -> Entity<EditorState> {
    view.request_editor.editor(key, "body-xml").editor(cx)
}

#[gpui_kit::test]
fn beautify_formats_xml_body_in_the_editor(cx: &mut TestAppContext) {
    let (window, key) = xml_body_window(cx, "body-beautify-xml");
    window
        .update(cx, |view, _, cx| {
            assert_eq!(body_data(view, key), COMPACT_XML);
            assert_eq!(
                body_editor(view, key, cx).read(cx).value().to_string(),
                COMPACT_XML,
                "the editor starts from the stored body"
            );
            view.beautify_request_body(key, cx);
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |view, _, cx| {
            assert_eq!(
                body_data(view, key),
                PRETTY_XML,
                "beautify should format the stored XML body"
            );
            assert_eq!(
                body_editor(view, key, cx).read(cx).value().to_string(),
                PRETTY_XML,
                "the editor should show the formatted XML without a reload"
            );
        })
        .unwrap();
}

#[gpui_kit::test]
fn beautify_button_formats_xml_from_the_toolbar(cx: &mut TestAppContext) {
    let (window, key) = xml_body_window(cx, "body-beautify-xml-button");
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    let selector: &'static str =
        Box::leak(format!("body-beautify-{}", key.slot()).into_boxed_str());
    let button = visual
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("the XML body should offer a Beautify button ({selector})"));
    visual.simulate_click(button.center(), Modifiers::default());
    visual.run_until_parked();
    drop(visual);
    window
        .update(cx, |view, _, cx| {
            assert_eq!(body_data(view, key), PRETTY_XML);
            assert_eq!(
                body_editor(view, key, cx).read(cx).value().to_string(),
                PRETTY_XML
            );
        })
        .unwrap();
}

#[gpui_kit::test]
fn beautify_formats_xml_while_the_editor_is_focused(cx: &mut TestAppContext) {
    let (window, key) = xml_body_window(cx, "body-beautify-xml-focused");
    window
        .update(cx, |view, window, cx| {
            let editor = body_editor(view, key, cx);
            editor.update(cx, |editor, cx| editor.focus(window, cx));
            view.beautify_request_body(key, cx);
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |view, _, cx| {
            assert_eq!(body_data(view, key), PRETTY_XML);
            assert_eq!(
                body_editor(view, key, cx).read(cx).value().to_string(),
                PRETTY_XML,
                "a focused editor should still adopt the formatted body"
            );
        })
        .unwrap();
}

fn multipart_parts(
    view: &RestazyApp,
    key: restazy_core::RequestKey,
) -> Vec<(String, MultipartPartKind, MultipartValue, bool)> {
    let request = view
        .loaded_workspace
        .as_ref()
        .and_then(|loaded| loaded.workspace().request(key))
        .expect("the request stays loaded");
    let Some(RequestBody::Single(Body::Multipart(parts))) = request.http_body() else {
        panic!("the body should be multipart form data");
    };
    parts
        .iter()
        .map(|part| {
            (
                part.name.clone(),
                part.kind.clone(),
                part.value.clone(),
                part.disabled,
            )
        })
        .collect()
}

#[gpui_kit::test]
fn add_file_part_opens_the_picker_for_a_multipart_body(cx: &mut TestAppContext) {
    let (window, key) = body_window(
        cx,
        "body-multipart-add-file",
        Some(RequestBody::Single(Body::Multipart(Vec::new()))),
    );
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    let button = visual
        .debug_bounds("add-multipart-file")
        .expect("the form data body should offer an Add file action");
    visual.simulate_click(button.center(), Modifiers::default());
    visual.run_until_parked();
    drop(visual);
    assert!(
        cx.did_prompt_for_paths(),
        "adding a file part should open the file picker"
    );

    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("upload.txt");
    fs::write(&file, b"payload").unwrap();
    cx.simulate_path_prompt_response(|options| {
        assert!(options.files && !options.directories && !options.multiple);
        Some(vec![file.clone()])
    });
    cx.run_until_parked();

    window
        .update(cx, |view, _, _| {
            let parts = multipart_parts(view, key);
            assert_eq!(parts.len(), 1, "adding a file should add one part");
            assert_eq!(parts[0].0, "", "the new file part starts without a name");
            assert_eq!(parts[0].1, MultipartPartKind::File);
            let MultipartValue::Single(stored) = &parts[0].2 else {
                panic!("the file part should hold one path");
            };
            assert!(
                stored.ends_with("upload.txt"),
                "the chosen file should be stored on the part: {stored}"
            );
            assert!(
                std::path::Path::new(stored).is_relative(),
                "a file inside the workspace base is stored relative: {stored}"
            );
        })
        .unwrap();
}

#[gpui_kit::test]
fn url_encoded_body_switches_to_form_data_so_it_can_send_files(cx: &mut TestAppContext) {
    let (window, key) = body_window(
        cx,
        "body-url-encoded-to-form-data",
        Some(RequestBody::Single(Body::FormUrlEncoded(vec![
            FormField {
                name: "title".into(),
                value: "hello".into(),
                disabled: false,
            },
            FormField {
                name: "skip".into(),
                value: "x".into(),
                disabled: true,
            },
        ]))),
    );
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    let selector: &'static str =
        Box::leak(format!("form-body-use-form-data-{}", key.slot()).into_boxed_str());
    let button = visual
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("the URL-encoded body should offer {selector}"));
    visual.simulate_click(button.center(), Modifiers::default());
    visual.run_until_parked();
    assert!(
        visual.debug_bounds("add-multipart-file").is_some(),
        "converting should reveal the form data editor with file support"
    );
    drop(visual);

    window
        .update(cx, |view, _, _| {
            assert_eq!(
                multipart_parts(view, key),
                [
                    (
                        "title".to_owned(),
                        MultipartPartKind::Text,
                        MultipartValue::Single("hello".to_owned()),
                        false,
                    ),
                    (
                        "skip".to_owned(),
                        MultipartPartKind::Text,
                        MultipartValue::Single("x".to_owned()),
                        true,
                    ),
                ],
                "fields should become text parts with their state intact"
            );
        })
        .unwrap();

    // Switching back to the URL-encoded tab must restore the original fields.
    window
        .update(cx, |view, _, cx| {
            view.change_body_kind(key, BodyEditorKind::Form, cx);
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |view, _, _| {
            let request = view
                .loaded_workspace
                .as_ref()
                .and_then(|loaded| loaded.workspace().request(key))
                .expect("the request stays loaded");
            let Some(RequestBody::Single(Body::FormUrlEncoded(fields))) = request.http_body()
            else {
                panic!("the URL-encoded body should come back");
            };
            assert_eq!(
                fields
                    .iter()
                    .map(|field| (field.name.as_str(), field.value.as_str(), field.disabled))
                    .collect::<Vec<_>>(),
                [("title", "hello", false), ("skip", "x", true)]
            );
        })
        .unwrap();
}
