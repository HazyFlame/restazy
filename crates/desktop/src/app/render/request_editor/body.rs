use super::*;

impl RestazyApp {
    /// Formats the active JSON or XML request body in place.
    pub(in crate::app) fn beautify_request_body(
        &mut self,
        key: RequestKey,
        cx: &mut Context<Self>,
    ) {
        let Some(request) = self
            .loaded_workspace
            .as_ref()
            .and_then(|loaded| loaded.workspace().request(key))
        else {
            return;
        };
        let Some(RequestBody::Single(Body::Raw(raw))) = request.http_body() else {
            return;
        };
        let kind = raw.kind.clone();
        let source = raw.data.clone();
        match crate::body_format::beautify_raw_body(&source, kind) {
            Ok(pretty) if pretty != source => {
                self.edit_request(
                    key,
                    |request| {
                        if let Some(data) = raw_body_mut(request) {
                            *data = pretty;
                        }
                    },
                    cx,
                );
            }
            Ok(_) => {}
            Err(error) => {
                self.show_toast(ToastIntent::Error, error, cx);
            }
        }
    }

    pub(super) fn render_body_editor(
        &self,
        key: RequestKey,
        request: &Request,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let active_kind = body_kind(request);
        let choices = [
            ("None", BodyEditorKind::None),
            ("JSON", BodyEditorKind::Json),
            ("Text", BodyEditorKind::Text),
            ("XML", BodyEditorKind::Xml),
            ("SPARQL", BodyEditorKind::Sparql),
            ("URL Encoded", BodyEditorKind::Form),
            ("Form Data", BodyEditorKind::Multipart),
            ("File", BodyEditorKind::File),
        ];
        let choice_count = choices.len();
        let mut kind_buttons = div()
            .flex_none()
            .flex()
            .flex_wrap()
            .gap(px(theme.metrics.spacing_1));
        for (index, (label, kind)) in choices.into_iter().enumerate() {
            let kind_view = cx.weak_entity();
            kind_buttons = kind_buttons.child(components::editor_subtab(
                theme,
                ("body-kind", index),
                label,
                active_kind == label,
                index + 1,
                choice_count,
                move |_, _, cx| {
                    let _ = kind_view.update(cx, |view, cx| {
                        view.change_body_kind(key, kind, cx);
                    });
                },
            ));
        }
        if matches!(active_kind, "JSON" | "XML") {
            let beautify_view = cx.weak_entity();
            kind_buttons = kind_buttons.child(components::editor_action_button(
                theme,
                ("body-beautify", key.slot()),
                "Beautify",
                false,
                move |_, _, cx| {
                    let _ = beautify_view.update(cx, |view, cx| {
                        view.beautify_request_body(key, cx);
                    });
                },
            ));
        }

        let mut editor = div()
            .size_full()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .gap(px(theme.metrics.spacing_2))
            .child(kind_buttons);
        match request.http_body() {
            Some(RequestBody::Single(Body::Raw(raw))) => {
                let body_view = cx.weak_entity();
                editor = editor.child(
                    div()
                        .id("request-body-editor")
                        .debug_selector(|| "request-body-editor".into())
                        .flex_1()
                        .min_h(px(0.0))
                        .child(components::body_text_input(
                            theme,
                            self.request_editor.editor(
                                key,
                                match raw.kind {
                                    RawBodyKind::Json => "body-json",
                                    RawBodyKind::Xml => "body-xml",
                                    RawBodyKind::Sparql => "body-sparql",
                                    _ => "body-text",
                                },
                            ),
                            format!("request-body-{}-{:?}", key.slot(), raw.kind),
                            raw.data.clone(),
                            match raw.kind {
                                RawBodyKind::Json => components::BodySyntax::Json,
                                RawBodyKind::Xml => components::BodySyntax::Xml,
                                _ => components::BodySyntax::Plain,
                            },
                            self.variable_context(cx),
                            move |value, _, input_cx| {
                                let _ = body_view.update(input_cx, |view, cx| {
                                    view.edit_request(
                                        key,
                                        |request| {
                                            if let Some(data) = raw_body_mut(request) {
                                                *data = value.to_string();
                                            }
                                        },
                                        cx,
                                    );
                                });
                            },
                        )),
                );
            }
            Some(RequestBody::Single(Body::FormUrlEncoded(_))) => {
                editor = editor
                    .child(self.render_key_value_editor(
                        key,
                        request,
                        KeyValueEditorKind::Form,
                        theme,
                        None,
                        cx,
                    ))
                    .child(self.render_form_file_hint(key, theme, cx));
            }
            Some(RequestBody::Single(Body::Multipart(parts))) => {
                editor = editor.child(self.render_multipart_body_editor(key, parts, theme, cx));
            }
            Some(RequestBody::Single(Body::File(files))) => {
                editor = editor.child(self.render_file_body_editor(key, files, theme, cx));
            }
            Some(_) => {
                editor = editor.child(
                    div()
                        .p(px(theme.metrics.spacing_3))
                        .rounded(px(theme.metrics.radius_small))
                        .bg(theme.colors.surfaces.window)
                        .text_color(theme.colors.text.secondary)
                        .child(format!(
                            "This request uses a {active_kind} body. Choose a raw body type to replace it."
                        )),
                );
            }
            None => {
                editor = editor.child(placeholder_message(theme, "This request has no body."));
            }
        }
        editor.into_any_element()
    }

    /// URL-encoded forms cannot carry files, so offer the multipart body that
    /// can without making the user rebuild their fields.
    fn render_form_file_hint(
        &self,
        key: RequestKey,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let convert_view = cx.weak_entity();
        div()
            .flex()
            .items_center()
            .gap(px(theme.metrics.spacing_2))
            .text_size(px(theme.typography.caption_size))
            .text_color(theme.colors.text.secondary)
            .child("URL-encoded forms cannot carry files.")
            .child(components::editor_action_button(
                theme,
                ("form-body-use-form-data", key.slot()),
                "Use form data",
                false,
                move |_, _, cx| {
                    let _ = convert_view.update(cx, |view, cx| {
                        view.convert_form_body_to_form_data(key, cx);
                    });
                },
            ))
            .into_any_element()
    }
}
