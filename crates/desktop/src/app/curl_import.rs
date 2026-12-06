use super::*;
use restazy_application::parse_curl;

use crate::structure_editor::CurlImport;

impl CurlImport {
    fn contains_credentials(&self) -> bool {
        self.parsed
            .as_ref()
            .and_then(|result| result.as_ref().ok())
            .is_some_and(|request| {
                request.authentication.is_some()
                    || request.headers.iter().any(|header| {
                        [
                            "authorization",
                            "proxy-authorization",
                            "cookie",
                            "set-cookie",
                            "x-api-key",
                            "api-key",
                        ]
                        .iter()
                        .any(|name| header.name.eq_ignore_ascii_case(name))
                    })
            })
    }
}

/// True when an address-bar value should be treated as a pasted cURL command.
pub(super) fn is_curl_input(value: &str) -> bool {
    // Compare bytes instead of slicing the string: the address bar is live text,
    // and an IME composition can put a multi-byte character across the fourth
    // byte, where a `&value[..4]` slice would panic mid-keystroke.
    let value = value.trim_start().as_bytes();
    value.len() > 4
        && value[..4].eq_ignore_ascii_case(b"curl")
        && matches!(value[4], b' ' | b'\t' | b'\n' | b'\r' | b'\\')
}

/// Applies a parsed cURL command to an existing request without replacing its
/// metadata or documentation.
fn apply_imported_curl(target: &mut Request, parsed: Request) {
    let body = parsed.http_body().cloned();
    target.method = parsed.method;
    target.url = parsed.url;
    target.headers = parsed.headers;
    target.query_parameters = parsed.query_parameters;
    target.path_parameters = parsed.path_parameters;
    target.authentication = parsed.authentication;
    // Incremental saves cannot persist settings or protocol changes. The address
    // bar edits the open request, so keep its saved settings and protocol and
    // replace only the HTTP body when it has one.
    if matches!(target.kind, restazy_core::RequestKind::Http { .. }) {
        target.kind = restazy_core::RequestKind::Http { body };
    }
}

impl RestazyApp {
    /// Handles URL-bar edits, importing a pasted cURL command when present.
    pub(super) fn apply_url_bar_input(
        &mut self,
        key: RequestKey,
        value: gpui_kit::SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = value.as_ref();
        let websocket = self
            .loaded_workspace
            .as_ref()
            .and_then(|loaded| loaded.workspace().request(key))
            .is_some_and(|request| request.kind.is_websocket());
        if websocket || !is_curl_input(input) {
            self.edit_request(key, |request| apply_url_bar_value(request, input), cx);
            return;
        }
        match parse_curl(input) {
            Ok(parsed) if matches!(parsed.kind, restazy_core::RequestKind::Http { .. }) => {
                self.edit_request(key, |request| apply_imported_curl(request, parsed), cx);
                // A pasted command is imported for its payload, so reveal the body
                // that was just imported instead of leaving the address bar active.
                if self
                    .loaded_workspace
                    .as_ref()
                    .and_then(|loaded| loaded.workspace().request(key))
                    .is_some_and(|request| {
                        request.kind.protocol() == restazy_core::RequestProtocol::Http
                    })
                {
                    self.request_editor.set_section(key, EditorSection::Body);
                }
                // The address bar only adopts an external value while unfocused,
                // so move focus off the stale cURL text; otherwise the imported
                // URL would not appear until the field was clicked away.
                self.focus_handle.focus(window, cx);
                self.show_toast(
                    ToastIntent::Success,
                    "cURL command imported into this request.",
                    cx,
                );
            }
            Ok(_) => {
                self.show_toast(
                    ToastIntent::Error,
                    "Only HTTP cURL commands can be imported into the address bar.",
                    cx,
                );
                cx.notify();
            }
            Err(error) => {
                self.show_toast(
                    ToastIntent::Error,
                    format!("Cannot import cURL: {error}"),
                    cx,
                );
                cx.notify();
            }
        }
    }

    pub(super) fn curl_import_in_progress(&self) -> bool {
        self.structure_task.is_some()
            && self
                .structure_dialog
                .as_ref()
                .is_some_and(|dialog| dialog.curl.is_some())
    }

    pub(super) fn open_curl_import_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.loaded_workspace.is_none() || self.loading || self.has_active_workspace_write() {
            return;
        }
        self.curl_parse_task = None;
        self.create_environment_dialog = None;
        self.structure_dialog = Some(StructureDialog::import_curl(
            self.selected_parent_selector(),
        ));
        self.expand_destination_ancestors();
        self.destination_scroll = ScrollHandle::new();
        self.revealed_destination = None;
        self.structure_dialog_focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn edit_curl_command(&mut self, command: String, cx: &mut Context<Self>) {
        if self.structure_task.is_some() {
            return;
        }
        let Some(curl) = self
            .structure_dialog
            .as_mut()
            .and_then(|dialog| dialog.curl.as_mut())
        else {
            return;
        };
        if curl.committed {
            return;
        }
        curl.command = command.clone();
        curl.parsed = None;
        curl.error = None;
        // Replacing the task cancels delivery of an obsolete preview, including
        // after closing and reopening the dialog with the same command.
        self.curl_parse_task = Some(cx.spawn(async move |view, cx| {
            let parsed = cx
                .background_spawn(async move { parse_curl(&command) })
                .await;
            let _ = view.update(cx, |view, cx| {
                if let Some(curl) = view
                    .structure_dialog
                    .as_mut()
                    .and_then(|dialog| dialog.curl.as_mut())
                {
                    curl.parsed = Some(parsed);
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    pub(super) fn set_curl_import_error(&mut self, message: String, cx: &mut Context<Self>) {
        if let Some(curl) = self
            .structure_dialog
            .as_mut()
            .and_then(|dialog| dialog.curl.as_mut())
        {
            curl.error = Some(message);
            cx.notify();
        }
    }

    pub(super) fn curl_import_disabled(&self) -> bool {
        self.loading
            || self.has_active_workspace_write()
            || self.structure_dialog.as_ref().is_none_or(|dialog| {
                dialog.name.trim().is_empty()
                    || dialog.curl.as_ref().is_none_or(|curl| {
                        curl.committed
                            || curl.destination_required
                            || !matches!(curl.parsed, Some(Ok(_)))
                    })
            })
    }

    pub(super) fn render_curl_import_dialog(
        &self,
        theme: Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let dialog = self
            .structure_dialog
            .as_ref()
            .expect("import dialog exists");
        let curl = dialog.curl.as_ref().expect("import state exists");
        let busy = self.structure_task.is_some();
        let locked = busy || curl.committed;
        let name_view = cx.weak_entity();
        let command_view = cx.weak_entity();
        let cancel_view = cx.weak_entity();
        let submit_view = cx.weak_entity();
        let mut form = div()
            .mt(px(theme.metrics.spacing_4))
            .flex()
            .flex_col()
            .gap(px(theme.metrics.spacing_3))
            .child(components::dialog_field(
                theme,
                "Request name",
                components::dialog_text_input(
                    theme,
                    "curl-name",
                    dialog.name.clone(),
                    "",
                    true,
                    move |value, _, cx| {
                        let _ = name_view.update(cx, |view, cx| {
                            if !locked && let Some(dialog) = view.structure_dialog.as_mut() {
                                dialog.name = value.to_string();
                            }
                            cx.notify();
                        });
                    },
                    |_, _, _| {},
                )
                .disabled(locked),
            ))
            .child(self.render_destination_picker(theme, cx))
            .child(components::dialog_field(
                theme,
                "cURL command",
                div()
                    .h(px(140.0))
                    .capture_action(|_: &gpui_kit::base::input::Escape, window, cx| {
                        window.dispatch_action(Box::new(CancelStructureDialog), cx);
                        cx.stop_propagation();
                    })
                    .child(components::curl_command_input(
                        theme,
                        "curl-command".into(),
                        curl.command.clone(),
                        locked,
                        move |value, _, cx| {
                            let _ = command_view.update(cx, |view, cx| {
                                view.edit_curl_command(value.to_string(), cx);
                            });
                        },
                    )),
            ));
        if let Some(Ok(request)) = &curl.parsed {
            form = form.child(
                div()
                    .text_size(px(theme.typography.caption_size))
                    .text_color(theme.colors.text.secondary)
                    .whitespace_normal()
                    .child(format!(
                        "{} {}\n{} headers · {} query parameters · {} path parameters · {} body",
                        request.method.as_deref().unwrap_or("GET"),
                        request.url.as_deref().unwrap_or(""),
                        request.headers.len(),
                        request.query_parameters.len(),
                        request.path_parameters.len(),
                        usize::from(request.http_body().is_some())
                    )),
            );
        } else if !curl.command.is_empty() {
            let message = match &curl.parsed {
                Some(Err(error)) => format!(
                    "Cannot import: {error}. Use one supported POSIX cURL command with inline values."
                ),
                _ => "Parsing command…".into(),
            };
            form = form.child(
                div()
                    .text_size(px(theme.typography.caption_size))
                    .text_color(theme.colors.status.error)
                    .child(message),
            );
        }
        if curl.contains_credentials() {
            form = form.child(div().text_size(px(theme.typography.caption_size)).text_color(theme.colors.status.warning)
                .child("Authentication headers or cookies will be persisted in plaintext in the collection. Remove sensitive values before importing if needed."));
        }
        if dialog.name.trim().is_empty() && !curl.command.is_empty() {
            form = form.child(
                div()
                    .text_size(px(theme.typography.caption_size))
                    .text_color(theme.colors.status.error)
                    .child("Request name is required."),
            );
        }
        if curl.destination_required {
            form = form.child(div().text_size(px(theme.typography.caption_size)).text_color(theme.colors.status.error)
                .child("The destination folder was removed. Select a destination before importing."));
        }
        if let Some(error) = &curl.error {
            form = form.child(
                div()
                    .text_size(px(theme.typography.caption_size))
                    .text_color(theme.colors.status.error)
                    .child(error.clone()),
            );
        }
        let content = components::dialog_surface(
            theme,
            "curl-import-dialog",
            components::COMPACT_DIALOG_WIDTH,
        )
        .max_h(window.viewport_size().height - px(theme.metrics.spacing_4 * 2.0))
        .overflow_y_scroll()
        .child(components::dialog_title(theme, "Import from cURL"))
        .child(form)
        .child(
            components::dialog_actions(theme)
                .child(components::dialog_action_button(
                    theme,
                    "curl-cancel",
                    "Cancel",
                    components::DialogActionStyle::Secondary,
                    None,
                    busy,
                    move |_, window, cx| {
                        let _ = cancel_view.update(cx, |view, cx| {
                            if view.structure_task.is_some() {
                                return;
                            }
                            view.curl_parse_task = None;
                            view.structure_dialog = None;
                            view.tree_focus_handle.focus(window, cx);
                            cx.notify();
                        });
                    },
                ))
                .child(components::dialog_action_button(
                    theme,
                    "curl-import",
                    if busy {
                        "Importing…"
                    } else {
                        "Import Request"
                    },
                    components::DialogActionStyle::Primary,
                    components::shortcut_label_for_action_in_context(
                        window,
                        &SubmitStructureDialog,
                        "CurlImportDialog",
                    ),
                    self.curl_import_disabled(),
                    move |_, window, cx| {
                        let _ = submit_view
                            .update(cx, |view, cx| view.submit_structure_dialog(window, cx));
                    },
                )),
        );
        components::dialog_layer(
            theme,
            &self.structure_dialog_focus,
            "CurlImportDialog",
            content,
        )
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_bar_only_imports_curl_prefixed_input() {
        assert!(is_curl_input("curl https://example.test"));
        assert!(is_curl_input("  CURL -X POST https://example.test"));
        assert!(!is_curl_input("curl"));
        assert!(!is_curl_input("https://example.test"));
        assert!(!is_curl_input("curlx https://example.test"));
    }

    #[test]
    fn address_bar_detection_accepts_multibyte_text_at_the_prefix() {
        // A Vietnamese IME turns `{{hos` into `{{hó` while typing, which puts a
        // two-byte character across the fourth byte of the address bar.
        assert!(!is_curl_input("{{hó"));
        assert!(!is_curl_input("{{họs"));
        assert!(!is_curl_input("café"));
        assert!(is_curl_input("curl https://example.test/ó"));
        assert!(!is_curl_input("củrl https://example.test"));
    }

    #[test]
    fn address_bar_import_replaces_request_fields_but_keeps_metadata() {
        let name = "Existing request".to_owned();
        let mut target = Request {
            metadata: restazy_core::ItemMetadata {
                name: Some(name.clone()),
                ..Default::default()
            },
            settings: restazy_core::RequestSettings {
                max_redirects: Some(7),
                ..Default::default()
            },
            ..Request::default()
        };
        let parsed = parse_curl(
            "curl -X PUT 'https://example.test/items?draft=1' -H 'Accept: text/xml' --data-raw '<a/>'",
        )
        .unwrap();
        apply_imported_curl(&mut target, parsed);
        assert_eq!(target.metadata.name, Some(name));
        assert_eq!(target.method.as_deref(), Some("PUT"));
        assert_eq!(
            target.url.as_deref(),
            Some("https://example.test/items?draft=1")
        );
        assert!(target.headers.iter().any(|header| header.name == "Accept"));
        assert_eq!(target.settings.max_redirects, Some(7));
        let Some(restazy_core::RequestBody::Single(restazy_core::Body::Raw(body))) =
            target.http_body()
        else {
            panic!("expected raw body")
        };
        assert_eq!(body.kind, restazy_core::RawBodyKind::Xml);
    }

    #[test]
    fn address_bar_import_keeps_the_existing_protocol() {
        let mut target = Request {
            kind: restazy_core::RequestKind::Graphql { body: None },
            ..Request::default()
        };
        let parsed = parse_curl("curl https://example.test --data-raw '{\"a\":1}'").unwrap();
        apply_imported_curl(&mut target, parsed);
        assert!(target.kind.is_graphql());
        assert_eq!(target.url.as_deref(), Some("https://example.test"));
    }

    #[test]
    fn warns_for_literal_authentication_and_cookies_without_exposing_values() {
        for command in [
            "curl https://example.test -u user:password",
            "curl https://example.test -H 'aUtHoRiZaTiOn: Bearer token'",
            "curl https://example.test -H 'Proxy-Authorization: Basic token'",
            "curl https://example.test -b 'session=token'",
            "curl https://example.test -H 'X-Api-Key: token'",
        ] {
            let curl = CurlImport {
                parsed: Some(parse_curl(command)),
                ..Default::default()
            };
            assert!(curl.contains_credentials());
        }
        let curl = CurlImport {
            parsed: Some(parse_curl(
                "curl https://example.test -H 'Accept: application/json'",
            )),
            ..Default::default()
        };
        assert!(!curl.contains_credentials());
    }
}
