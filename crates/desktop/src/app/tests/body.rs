use super::*;
use gpui_kit::Entity;
use gpui_kit::base::input::EditorState;
use restazy_core::{Body, RawBody, RawBodyKind, RequestBody, RequestKind};

const COMPACT_XML: &str = "<root><item id=\"1\">text</item><empty/></root>";
const PRETTY_XML: &str = "<root>\n  <item id=\"1\">text</item>\n  <empty/>\n</root>";

fn xml_body_window(
    cx: &mut TestAppContext,
    suffix: &str,
) -> (gpui_kit::WindowHandle<RestazyApp>, restazy_core::RequestKey) {
    cx.update(Theme::init);
    cx.update(bind_platform_hotkeys);
    let path = writable_structure_fixture(suffix);
    let mut workspace = restazy_opencollection::load_workspace(&path).unwrap();
    let key = workspace.requests()[0].key();
    workspace.request_mut(key).unwrap().kind = RequestKind::Http {
        body: Some(RequestBody::Single(Body::Raw(RawBody {
            kind: RawBodyKind::Xml,
            data: COMPACT_XML.to_owned(),
        }))),
    };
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
