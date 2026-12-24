use super::*;

pub(crate) fn suggested_postman_export_filename(name: &str) -> String {
    let stem = name
        .trim()
        .chars()
        .map(|character| {
            if matches!(character, '/' | '\\' | ':' | '\0') {
                '-'
            } else {
                character
            }
        })
        .collect::<String>();
    let stem = stem.trim_matches([' ', '.', '-']);
    format!(
        "{}.postman_collection.json",
        if stem.is_empty() { "Collection" } else { stem }
    )
}

impl RestazyApp {
    pub(super) fn choose_postman_export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(workspace) = self
            .loaded_workspace
            .as_ref()
            .map(|loaded| loaded.workspace().clone())
        else {
            self.show_toast(
                ToastIntent::Error,
                "Open a collection before exporting it as a Postman collection.",
                cx,
            );
            return;
        };
        let filename = suggested_postman_export_filename(&self.workspace_name());
        let receiver = cx.prompt_for_new_path(&self.new_collection_directory(), Some(&filename));
        let view = cx.weak_entity();
        window
            .spawn(cx, async move |cx| {
                let destination = match receiver.await {
                    Ok(Ok(Some(path))) => path,
                    Ok(Ok(None)) | Err(_) => return,
                    Ok(Err(error)) => {
                        let _ = view.update_in(cx, |view, _, cx| {
                            view.show_toast(
                                ToastIntent::Error,
                                format!("Could not open the export destination picker: {error}"),
                                cx,
                            );
                        });
                        return;
                    }
                };
                let exported_destination = destination.clone();
                let result = cx
                    .background_spawn(async move {
                        let collection = workspace.to_collection();
                        let exported =
                            restazy_application::export::export_postman_collection(&collection)
                                .map_err(|error| error.to_string())?;
                        restazy_application::export::write_export_file(
                            &destination,
                            &exported.json,
                        )
                        .map_err(|error| error.to_string())?;
                        Ok::<_, String>(exported.warnings.len())
                    })
                    .await;
                let _ = view.update_in(cx, |view, _, cx| match result {
                    Ok(0) => view.show_toast(
                        ToastIntent::Success,
                        format!(
                            "Exported Postman collection to {}.",
                            exported_destination.display()
                        ),
                        cx,
                    ),
                    Ok(warnings) => view.show_toast(
                        ToastIntent::Warning,
                        format!(
                            "Exported Postman collection to {} with {warnings} warning(s) for unsupported features.",
                            exported_destination.display()
                        ),
                        cx,
                    ),
                    Err(error) => view.show_toast(
                        ToastIntent::Error,
                        format!("Could not export the Postman collection: {error}"),
                        cx,
                    ),
                });
            })
            .detach();
    }
}
