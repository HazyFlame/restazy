//! Postman Collection v2.1 JSON export adapter.
//!
//! Exports Restazy's serialization-independent domain collection as an official
//! Postman Collection v2.1 document that Postman can import directly.

use std::{error::Error, fmt};

use restazy_core::{
    Authentication, AuthenticationKind, AuthenticationValue, Body, Collection, CollectionItem,
    Documentation, Environment, EnvironmentVariable, Folder, GraphqlBody, GraphqlOperation, Header,
    ItemMetadata, MultipartPart, MultipartPartKind, MultipartValue, QueryParameter, RawBodyKind,
    Request, RequestBody, RequestKind, Variable, VariableValue, VariableValueSet,
    VariableValueType,
};
use serde_json::{Map, Value, json};

use crate::COLLECTION_VARIABLES_ENVIRONMENT;

/// Postman Collection v2.1 JSON schema identifier.
pub const POSTMAN_COLLECTION_SCHEMA_V2_1: &str =
    "https://schema.getpostman.com/json/collection/v2.1.0/collection.json";

/// One domain feature that the Postman collection format cannot represent.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PostmanExportWarning {
    /// Stable machine-readable warning code.
    pub code: &'static str,
    /// Domain resource type that produced the warning.
    pub resource_type: &'static str,
    /// Collection-relative resource identifier, when available.
    pub resource_id: Option<String>,
    /// Human-readable explanation.
    pub message: String,
}

/// Serialized Postman collection and its compatibility warnings.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExportedPostmanCollection {
    /// Pretty-printed Postman Collection v2.1 JSON.
    pub json: String,
    /// Deterministically ordered export warnings.
    pub warnings: Vec<PostmanExportWarning>,
}

/// Failure to serialize a Postman collection export.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PostmanExportError {
    /// The JSON document could not be serialized.
    Serialize(String),
}

impl fmt::Display for PostmanExportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Serialize(message) => {
                write!(formatter, "cannot serialize Postman collection: {message}")
            }
        }
    }
}

impl Error for PostmanExportError {}

/// Converts a domain collection into a Postman Collection v2.1 JSON document.
///
/// Unsupported domain features are omitted or reduced as documented by the returned
/// warnings; the export itself never fails for them.
///
/// # Errors
///
/// Returns [`PostmanExportError::Serialize`] when JSON serialization fails.
pub fn export_postman_collection(
    collection: &Collection,
) -> Result<ExportedPostmanCollection, PostmanExportError> {
    let mut warnings = Vec::new();
    let mut info = Map::new();
    info.insert(
        "name".to_owned(),
        json!(
            collection
                .metadata
                .name
                .as_deref()
                .filter(|name| !name.trim().is_empty())
                .unwrap_or("Untitled Collection")
        ),
    );
    info.insert("schema".to_owned(), json!(POSTMAN_COLLECTION_SCHEMA_V2_1));
    if let Some(description) = collection_description(&collection.metadata) {
        info.insert("description".to_owned(), json!(description));
    }
    if let Some(version) = collection
        .metadata
        .version
        .as_deref()
        .filter(|version| !version.trim().is_empty())
    {
        info.insert("version".to_owned(), version_json(version));
    }

    let mut document = Map::new();
    document.insert("info".to_owned(), Value::Object(info));
    document.insert(
        "item".to_owned(),
        Value::Array(export_items(&collection.items, "items", &mut warnings)),
    );

    if let Some(environment) = collection
        .environments
        .iter()
        .find(|environment| environment.name == COLLECTION_VARIABLES_ENVIRONMENT)
    {
        let variables = export_collection_variables(environment, &mut warnings);
        if !variables.is_empty() {
            document.insert("variable".to_owned(), Value::Array(variables));
        }
    }
    let other_environments = collection
        .environments
        .iter()
        .filter(|environment| environment.name != COLLECTION_VARIABLES_ENVIRONMENT)
        .count();
    if other_environments > 0 {
        warnings.push(warning(
            "environments_not_exported",
            "collection",
            None,
            format!(
                "{other_environments} environment(s) are not part of the Postman collection format; export them as Postman environment files"
            ),
        ));
    }
    if !collection.client_certificates.is_empty() {
        warnings.push(warning(
            "client_certificates_omitted",
            "collection",
            None,
            "Postman collection files cannot carry client certificate configuration",
        ));
    }

    let mut json = serde_json::to_string_pretty(&Value::Object(document))
        .map_err(|error| PostmanExportError::Serialize(error.to_string()))?;
    json.push('\n');
    Ok(ExportedPostmanCollection { json, warnings })
}

fn warning(
    code: &'static str,
    resource_type: &'static str,
    resource_id: Option<&str>,
    message: impl Into<String>,
) -> PostmanExportWarning {
    PostmanExportWarning {
        code,
        resource_type,
        resource_id: resource_id.map(str::to_owned),
        message: message.into(),
    }
}

fn documentation_text(documentation: &Documentation) -> Option<&str> {
    match documentation {
        Documentation::Text(text) | Documentation::Content { content: text, .. } => Some(text),
        Documentation::Null => None,
    }
}

fn collection_description(metadata: &restazy_core::CollectionMetadata) -> Option<String> {
    metadata
        .summary
        .as_deref()
        .filter(|summary| !summary.trim().is_empty())
        .map(str::to_owned)
        .or_else(|| {
            metadata
                .docs
                .as_ref()
                .and_then(documentation_text)
                .filter(|text| !text.trim().is_empty())
                .map(str::to_owned)
        })
}

fn version_json(version: &str) -> Value {
    let trimmed = version.trim();
    let (core, identifier) = match trimmed.split_once('-') {
        Some((core, identifier)) => (core, Some(identifier)),
        None => (trimmed, None),
    };
    let mut parts = core.split('.');
    let parsed = (
        parts.next().and_then(|part| part.parse::<u64>().ok()),
        parts.next().and_then(|part| part.parse::<u64>().ok()),
        parts.next().and_then(|part| part.parse::<u64>().ok()),
    );
    if let (Some(major), Some(minor), Some(patch)) = parsed
        && parts.next().is_none()
    {
        let mut object = Map::new();
        object.insert("major".to_owned(), json!(major));
        object.insert("minor".to_owned(), json!(minor));
        object.insert("patch".to_owned(), json!(patch));
        if let Some(identifier) = identifier.filter(|identifier| !identifier.is_empty()) {
            object.insert("identifier".to_owned(), json!(identifier));
        }
        return Value::Object(object);
    }
    Value::String(trimmed.to_owned())
}

fn item_name(metadata: &ItemMetadata, fallback: &str) -> String {
    metadata
        .name
        .as_deref()
        .filter(|name| !name.trim().is_empty())
        .unwrap_or(fallback)
        .to_owned()
}

fn item_description(metadata: &ItemMetadata, docs: Option<&Documentation>) -> Option<String> {
    metadata
        .description
        .as_ref()
        .and_then(documentation_text)
        .filter(|text| !text.trim().is_empty())
        .or_else(|| {
            docs.and_then(documentation_text)
                .filter(|text| !text.trim().is_empty())
        })
        .map(str::to_owned)
}

fn export_items(
    items: &[CollectionItem],
    path: &str,
    warnings: &mut Vec<PostmanExportWarning>,
) -> Vec<Value> {
    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let resource_id = format!("{path}/{index}");
            match item {
                CollectionItem::Folder(folder) => export_folder(folder, &resource_id, warnings),
                CollectionItem::Request(request) => export_request(request, &resource_id, warnings),
            }
        })
        .collect()
}

fn export_folder(
    folder: &Folder,
    resource_id: &str,
    warnings: &mut Vec<PostmanExportWarning>,
) -> Value {
    let mut item = Map::new();
    item.insert(
        "name".to_owned(),
        json!(item_name(&folder.metadata, "Folder")),
    );
    if let Some(description) = item_description(&folder.metadata, folder.docs.as_ref()) {
        item.insert("description".to_owned(), json!(description));
    }
    item.insert(
        "item".to_owned(),
        Value::Array(export_items(&folder.items, resource_id, warnings)),
    );
    Value::Object(item)
}

fn export_request(
    request: &Request,
    resource_id: &str,
    warnings: &mut Vec<PostmanExportWarning>,
) -> Value {
    let mut item = Map::new();
    item.insert(
        "name".to_owned(),
        json!(item_name(&request.metadata, "Request")),
    );
    if let Some(description) = item_description(&request.metadata, None).or_else(|| {
        request
            .docs
            .as_deref()
            .filter(|docs| !docs.trim().is_empty())
            .map(str::to_owned)
    }) {
        item.insert("description".to_owned(), json!(description));
    }

    let mut request_object = Map::new();
    let method = match &request.kind {
        RequestKind::Http { .. } => request
            .method
            .as_deref()
            .filter(|method| !method.trim().is_empty())
            .unwrap_or("GET")
            .to_owned(),
        RequestKind::Graphql { .. } => request
            .method
            .as_deref()
            .filter(|method| !method.trim().is_empty())
            .unwrap_or("POST")
            .to_owned(),
        RequestKind::WebSocket { .. } => {
            warnings.push(warning(
                "websocket_exported_as_http",
                "request",
                Some(resource_id),
                "Postman collection v2.1 has no WebSocket request type; the request is exported as GET with its URL",
            ));
            "GET".to_owned()
        }
    };
    request_object.insert("method".to_owned(), json!(method));
    request_object.insert(
        "header".to_owned(),
        Value::Array(export_headers(&request.headers)),
    );
    let url = request.url.as_deref().unwrap_or_default();
    if request.url.is_none() {
        warnings.push(warning(
            "missing_url",
            "request",
            Some(resource_id),
            "the request has no URL; Postman receives an empty URL",
        ));
    }
    request_object.insert("url".to_owned(), export_url(request, url));
    if let Some(auth) = request
        .authentication
        .as_ref()
        .and_then(export_authentication)
    {
        request_object.insert("auth".to_owned(), auth);
    }
    let body = match &request.kind {
        RequestKind::Http { body } => body
            .as_ref()
            .and_then(|body| export_body(body, resource_id, warnings)),
        RequestKind::Graphql { body } => Some(export_graphql_body(body, resource_id, warnings)),
        RequestKind::WebSocket { .. } => None,
    };
    if let Some(body) = body {
        request_object.insert("body".to_owned(), body);
    }
    if request.runtime.assertions.is_some() {
        warnings.push(warning(
            "assertions_omitted",
            "request",
            Some(resource_id),
            "Restazy assertions cannot be represented as Postman scripts",
        ));
    }
    let settings = &request.settings;
    if settings.timeout.is_some()
        || settings.follow_redirects.is_some()
        || settings.max_redirects.is_some()
        || settings.keep_alive_interval.is_some()
    {
        warnings.push(warning(
            "settings_omitted",
            "request",
            Some(resource_id),
            "Restazy request execution settings cannot be represented in a Postman collection",
        ));
    }

    item.insert("request".to_owned(), Value::Object(request_object));
    item.insert("response".to_owned(), Value::Array(Vec::new()));
    Value::Object(item)
}

fn export_headers(headers: &[Header]) -> Vec<Value> {
    headers
        .iter()
        .map(|header| {
            let mut object = Map::new();
            object.insert("key".to_owned(), json!(header.name));
            object.insert("value".to_owned(), json!(header.value));
            if header.disabled {
                object.insert("disabled".to_owned(), json!(true));
            }
            Value::Object(object)
        })
        .collect()
}

fn export_url(request: &Request, raw_url: &str) -> Value {
    if request.query_parameters.is_empty() && request.path_parameters.is_empty() {
        return Value::String(raw_url.to_owned());
    }
    let parsed = parse_url(raw_url);
    let mut query = parsed.query;
    query.extend(request.query_parameters.iter().cloned());

    let mut raw = parsed.base.clone();
    let mut separator = '?';
    for parameter in query.iter().filter(|parameter| !parameter.disabled) {
        raw.push(separator);
        separator = '&';
        raw.push_str(&parameter.name);
        raw.push('=');
        raw.push_str(&parameter.value);
    }
    if let Some(hash) = parsed.hash.as_deref() {
        raw.push('#');
        raw.push_str(hash);
    }

    let mut object = Map::new();
    object.insert("raw".to_owned(), json!(raw));
    if let Some(protocol) = parsed.protocol {
        object.insert("protocol".to_owned(), json!(protocol));
    }
    if !parsed.host.is_empty() {
        object.insert("host".to_owned(), json!(parsed.host));
    }
    if !parsed.port.is_empty() {
        object.insert("port".to_owned(), json!(parsed.port));
    }
    if !parsed.path.is_empty() {
        object.insert("path".to_owned(), json!(parsed.path));
    }
    if !query.is_empty() {
        object.insert(
            "query".to_owned(),
            Value::Array(query.iter().map(parameter_json).collect()),
        );
    }
    if !request.path_parameters.is_empty() {
        object.insert(
            "variable".to_owned(),
            Value::Array(
                request
                    .path_parameters
                    .iter()
                    .map(path_parameter_json)
                    .collect(),
            ),
        );
    }
    if let Some(hash) = parsed.hash {
        object.insert("hash".to_owned(), json!(hash));
    }
    Value::Object(object)
}

fn parameter_json(parameter: &QueryParameter) -> Value {
    let mut object = Map::new();
    object.insert("key".to_owned(), json!(parameter.name));
    object.insert("value".to_owned(), json!(parameter.value));
    if parameter.disabled {
        object.insert("disabled".to_owned(), json!(true));
    }
    Value::Object(object)
}

fn path_parameter_json(parameter: &QueryParameter) -> Value {
    let mut object = Map::new();
    object.insert("key".to_owned(), json!(parameter.name));
    object.insert("value".to_owned(), json!(parameter.value));
    if parameter.disabled {
        object.insert("disabled".to_owned(), json!(true));
    }
    Value::Object(object)
}

struct ParsedUrl {
    base: String,
    protocol: Option<String>,
    host: Vec<String>,
    port: String,
    path: Vec<String>,
    hash: Option<String>,
    query: Vec<QueryParameter>,
}

fn parse_url(raw: &str) -> ParsedUrl {
    let (before_fragment, hash) = match raw.split_once('#') {
        Some((before, fragment)) => (before, Some(fragment.to_owned())),
        None => (raw, None),
    };
    let (base, query_text) = match before_fragment.split_once('?') {
        Some((base, query)) => (base, Some(query)),
        None => (before_fragment, None),
    };
    let query = query_text
        .map(|text| {
            text.split('&')
                .filter(|pair| !pair.is_empty())
                .map(|pair| {
                    let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
                    QueryParameter {
                        name: name.to_owned(),
                        value: value.to_owned(),
                        disabled: false,
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    let (protocol, remainder) = match base.split_once("://") {
        Some((scheme, remainder)) => ((!scheme.is_empty()).then(|| scheme.to_owned()), remainder),
        None => (None, base),
    };
    let (authority, path_text) = match remainder.find('/') {
        Some(index) => (&remainder[..index], &remainder[index..]),
        None => (remainder, ""),
    };
    let (host_text, port) = split_authority(authority);
    let host = host_segments(&host_text);
    let path = path_text
        .strip_prefix('/')
        .filter(|path| !path.is_empty())
        .map(|path| path.split('/').map(str::to_owned).collect())
        .unwrap_or_default();

    ParsedUrl {
        base: base.to_owned(),
        protocol,
        host,
        port,
        path,
        hash,
        query,
    }
}

fn split_authority(authority: &str) -> (String, String) {
    if authority.is_empty() || authority.contains('@') {
        return (authority.to_owned(), String::new());
    }
    if let Some(rest) = authority.strip_prefix('[')
        && let Some(end) = rest.find(']')
    {
        let host = &authority[..=end + 1];
        let port = authority[end + 2..].strip_prefix(':').unwrap_or_default();
        return (host.to_owned(), port.to_owned());
    }
    match authority.rsplit_once(':') {
        Some((host, port)) if !host.contains(':') && !port.is_empty() => {
            (host.to_owned(), port.to_owned())
        }
        _ => (authority.to_owned(), String::new()),
    }
}

fn host_segments(host: &str) -> Vec<String> {
    if host.is_empty() {
        return Vec::new();
    }
    if host.starts_with('[') || host.contains('@') || host.contains("{{") || !host.contains('.') {
        vec![host.to_owned()]
    } else {
        host.split('.').map(str::to_owned).collect()
    }
}

fn export_authentication(authentication: &Authentication) -> Option<Value> {
    if authentication.kind == AuthenticationKind::Inherit {
        return None;
    }
    let auth_type = authentication.kind.as_str();
    let attributes = authentication
        .properties
        .iter()
        .map(|(key, value)| {
            let exported_key = if authentication.kind == AuthenticationKind::ApiKey
                && key == "placement"
                && !authentication.properties.contains_key("in")
                && matches!(
                    value,
                    AuthenticationValue::String(value)
                        if matches!(value.as_str(), "header" | "query")
                ) {
                "in"
            } else {
                key.as_str()
            };
            auth_attribute(exported_key, value)
        })
        .collect::<Vec<_>>();
    let mut object = Map::new();
    object.insert("type".to_owned(), json!(auth_type));
    object.insert(auth_type.to_owned(), Value::Array(attributes));
    Some(Value::Object(object))
}

fn auth_attribute(key: &str, value: &AuthenticationValue) -> Value {
    let (json_value, type_name) = match value {
        AuthenticationValue::String(text) => (json!(text), "string"),
        AuthenticationValue::Boolean(flag) => (json!(flag), "boolean"),
        AuthenticationValue::Number(number) => (number_value(number), "number"),
        AuthenticationValue::Null => (Value::Null, "any"),
        AuthenticationValue::Sequence(_) | AuthenticationValue::Object(_) => {
            (authentication_value_json(value), "any")
        }
    };
    json!({
        "key": key,
        "value": json_value,
        "type": type_name,
    })
}

fn authentication_value_json(value: &AuthenticationValue) -> Value {
    match value {
        AuthenticationValue::String(text) => json!(text),
        AuthenticationValue::Boolean(flag) => json!(flag),
        AuthenticationValue::Number(number) => number_value(number),
        AuthenticationValue::Null => Value::Null,
        AuthenticationValue::Sequence(values) => {
            Value::Array(values.iter().map(authentication_value_json).collect())
        }
        AuthenticationValue::Object(values) => Value::Object(
            values
                .iter()
                .map(|(key, value)| (key.clone(), authentication_value_json(value)))
                .collect(),
        ),
    }
}

fn number_value(text: &str) -> Value {
    match serde_json::from_str::<Value>(text) {
        Ok(value) if value.is_number() => value,
        _ => Value::String(text.to_owned()),
    }
}

fn export_body(
    body: &RequestBody,
    resource_id: &str,
    warnings: &mut Vec<PostmanExportWarning>,
) -> Option<Value> {
    match body {
        RequestBody::Single(body) => export_single_body(body, resource_id, warnings),
        RequestBody::Variants(variants) => {
            if variants.len() > 1 {
                warnings.push(warning(
                    "body_variant_selected",
                    "request",
                    Some(resource_id),
                    "Postman collections hold one request body; only the selected body variant is exported",
                ));
            }
            let selected = variants
                .iter()
                .find(|variant| variant.selected)
                .or_else(|| variants.first())?;
            export_single_body(&selected.body, resource_id, warnings)
        }
    }
}

fn export_single_body(
    body: &Body,
    resource_id: &str,
    warnings: &mut Vec<PostmanExportWarning>,
) -> Option<Value> {
    match body {
        Body::Raw(raw) => {
            let language = match raw.kind {
                RawBodyKind::Json => "json",
                RawBodyKind::Xml => "xml",
                RawBodyKind::Sparql => "sparql",
                RawBodyKind::Text => "text",
            };
            Some(json!({
                "mode": "raw",
                "raw": raw.data,
                "options": { "raw": { "language": language } },
            }))
        }
        Body::FormUrlEncoded(fields) => {
            let entries: Vec<Value> = fields
                .iter()
                .map(|field| {
                    let mut object = Map::new();
                    object.insert("key".to_owned(), json!(field.name));
                    object.insert("value".to_owned(), json!(field.value));
                    object.insert("type".to_owned(), json!("text"));
                    if field.disabled {
                        object.insert("disabled".to_owned(), json!(true));
                    }
                    Value::Object(object)
                })
                .collect();
            Some(json!({ "mode": "urlencoded", "urlencoded": entries }))
        }
        Body::Multipart(parts) => {
            let entries: Vec<Value> = parts
                .iter()
                .map(|part| export_multipart_part(part, resource_id, warnings))
                .collect();
            Some(json!({ "mode": "formdata", "formdata": entries }))
        }
        Body::File(files) => {
            if files.len() > 1 {
                warnings.push(warning(
                    "multiple_file_bodies",
                    "request",
                    Some(resource_id),
                    "Postman file bodies hold one file; only the selected file is exported",
                ));
            }
            let file = files
                .iter()
                .find(|file| file.selected)
                .or_else(|| files.first())?;
            Some(json!({
                "mode": "file",
                "file": { "src": file.file_path },
            }))
        }
    }
}

fn export_multipart_part(
    part: &MultipartPart,
    resource_id: &str,
    warnings: &mut Vec<PostmanExportWarning>,
) -> Value {
    let mut object = Map::new();
    object.insert("key".to_owned(), json!(part.name));
    match part.kind {
        MultipartPartKind::Text => {
            let value = match &part.value {
                MultipartValue::Single(value) => value.clone(),
                MultipartValue::Multiple(values) => {
                    warnings.push(warning(
                        "multipart_multiple_text_joined",
                        "request",
                        Some(resource_id),
                        "Postman text form parts hold one value; multiple text values are joined with newlines",
                    ));
                    values.join("\n")
                }
            };
            object.insert("value".to_owned(), json!(value));
            object.insert("type".to_owned(), json!("text"));
        }
        MultipartPartKind::File => {
            let sources = match &part.value {
                MultipartValue::Single(value) => vec![value.clone()],
                MultipartValue::Multiple(values) => values.clone(),
            };
            object.insert("src".to_owned(), json!(sources));
            object.insert("type".to_owned(), json!("file"));
        }
    }
    if let Some(content_type) = &part.content_type {
        object.insert("contentType".to_owned(), json!(content_type));
    }
    if part.disabled {
        object.insert("disabled".to_owned(), json!(true));
    }
    Value::Object(object)
}

fn export_graphql_body(
    body: &Option<GraphqlBody>,
    resource_id: &str,
    warnings: &mut Vec<PostmanExportWarning>,
) -> Value {
    let operation = match body {
        None => None,
        Some(GraphqlBody::Single(operation)) => Some(operation),
        Some(GraphqlBody::Variants(variants)) => {
            if variants.len() > 1 {
                warnings.push(warning(
                    "graphql_variant_selected",
                    "request",
                    Some(resource_id),
                    "Postman GraphQL bodies hold one operation; only the selected variant is exported",
                ));
            }
            variants
                .iter()
                .find(|variant| variant.selected)
                .or_else(|| variants.first())
                .map(|variant| &variant.body)
        }
    };
    let mut graphql = Map::new();
    if let Some(operation) = operation {
        export_graphql_operation(operation, &mut graphql);
    }
    json!({ "mode": "graphql", "graphql": Value::Object(graphql) })
}

fn export_graphql_operation(operation: &GraphqlOperation, graphql: &mut Map<String, Value>) {
    if let Some(query) = &operation.query {
        graphql.insert("query".to_owned(), json!(query));
    }
    if let Some(variables) = &operation.variables {
        graphql.insert(
            "variables".to_owned(),
            json!(Value::Object(variables.clone()).to_string()),
        );
    }
    if let Some(operation_name) = &operation.operation_name {
        graphql.insert("operationName".to_owned(), json!(operation_name));
    }
    if let Some(extensions) = &operation.extensions {
        graphql.insert(
            "extensions".to_owned(),
            json!(Value::Object(extensions.clone()).to_string()),
        );
    }
}

fn export_collection_variables(
    environment: &Environment,
    warnings: &mut Vec<PostmanExportWarning>,
) -> Vec<Value> {
    environment
        .variables
        .iter()
        .filter_map(|variable| match variable {
            EnvironmentVariable::Plain(variable) => {
                export_collection_variable(variable, warnings)
            }
            EnvironmentVariable::Secret(variable) => {
                warnings.push(warning(
                    "secret_variable_omitted",
                    "collection_variable",
                    variable.name.as_deref(),
                    "secret variables have no stored value and cannot be exported to a Postman collection",
                ));
                None
            }
        })
        .collect()
}

fn export_collection_variable(
    variable: &Variable,
    warnings: &mut Vec<PostmanExportWarning>,
) -> Option<Value> {
    let Some(name) = variable
        .name
        .as_deref()
        .filter(|name| !name.trim().is_empty())
    else {
        warnings.push(warning(
            "nameless_variable_omitted",
            "collection_variable",
            None,
            "collection variables without a name cannot be exported to a Postman collection",
        ));
        return None;
    };
    let mut object = Map::new();
    object.insert("key".to_owned(), json!(name));
    let (value, type_name) = match variable.value.as_ref() {
        None => (json!(""), "string"),
        Some(VariableValueSet::Single(value)) => variable_value_json(value),
        Some(VariableValueSet::Variants(variants)) => {
            if variants.len() > 1 {
                warnings.push(warning(
                    "variable_variant_selected",
                    "collection_variable",
                    Some(name),
                    "Postman variables hold one value; only the selected variant is exported",
                ));
            }
            match variants
                .iter()
                .find(|variant| variant.selected)
                .or_else(|| variants.first())
            {
                Some(variant) => variable_value_json(&variant.value),
                None => (json!(""), "string"),
            }
        }
    };
    object.insert("value".to_owned(), value);
    object.insert("type".to_owned(), json!(type_name));
    if variable.disabled {
        object.insert("disabled".to_owned(), json!(true));
    }
    Some(Value::Object(object))
}

fn variable_value_json(value: &VariableValue) -> (Value, &'static str) {
    match value {
        VariableValue::String(text) => (json!(text), "string"),
        VariableValue::Typed { kind, data } => match kind {
            VariableValueType::String => (json!(data), "string"),
            VariableValueType::Number => (json!(data), "number"),
            VariableValueType::Boolean => (json!(data), "boolean"),
            VariableValueType::Null => (Value::Null, "any"),
            VariableValueType::Object => match serde_json::from_str::<Value>(data) {
                Ok(value @ Value::Object(_)) => (value, "object"),
                _ => (json!(data), "string"),
            },
        },
    }
}
