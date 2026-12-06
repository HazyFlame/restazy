//! Formatting for editable raw request bodies.

use restazy_core::RawBodyKind;

use crate::response_viewer::pretty_xml_text;

/// Formats a raw request body for the selected syntax.
///
/// Returns a user-facing error when the document cannot be parsed, leaving the
/// original body untouched in the editor.
pub(crate) fn beautify_raw_body(source: &str, kind: RawBodyKind) -> Result<String, String> {
    match kind {
        RawBodyKind::Json => {
            let value: serde_json::Value =
                serde_json::from_str(source).map_err(|_| "Body is not valid JSON.".to_owned())?;
            serde_json::to_string_pretty(&value)
                .map_err(|_| "Could not format this JSON body.".to_owned())
        }
        RawBodyKind::Xml => {
            pretty_xml_text(source).map_err(|_| "Body is not valid XML.".to_owned())
        }
        RawBodyKind::Text | RawBodyKind::Sparql => {
            Err("Beautify is available for JSON and XML bodies only.".to_owned())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beautify_formats_json_and_xml() {
        assert_eq!(
            beautify_raw_body(r#"{"name":"Ada","ok":true}"#, RawBodyKind::Json).unwrap(),
            "{\n  \"name\": \"Ada\",\n  \"ok\": true\n}"
        );
        assert_eq!(
            beautify_raw_body("<root><item id=\"1\"/></root>", RawBodyKind::Xml).unwrap(),
            "<root>\n  <item id=\"1\"/>\n</root>"
        );
    }

    #[test]
    fn beautify_rejects_invalid_and_unsupported_bodies() {
        assert!(beautify_raw_body("{not json", RawBodyKind::Json).is_err());
        assert!(beautify_raw_body("<root><a></b></root>", RawBodyKind::Xml).is_err());
        assert!(beautify_raw_body("hello", RawBodyKind::Text).is_err());
    }
}
