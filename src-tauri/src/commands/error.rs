//! Frontend へ渡すコマンドエラー。
//! 表示言語に合わせて Frontend が文を組み立てられるよう、エラーの種類（`code`）と埋め込む値を渡す。
//! `message` は英語の文で、Frontend が知らない `code` のときに使う

use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use thiserror::Error;

use crate::domain::cloud_library::CloudLibraryError;
use crate::domain::{
    CsvError, DomainError, EditError, NewNodeSetError, NodeId, OPC_UA_NAMESPACE_URI,
};
use crate::xml::variant::VariantError;
use crate::xml::XmlError;

#[derive(Debug, Error)]
pub enum CommandError {
    #[error("Failed to read {path}: {source}")]
    Io {
        path: String,
        source: std::io::Error,
    },
    #[error("Failed to write {path}: {source}")]
    Write {
        path: String,
        source: std::io::Error,
    },
    #[error(transparent)]
    Xml(#[from] XmlError),
    #[error("No NodeSet is open")]
    NoDocument,
    #[error(transparent)]
    Edit(#[from] EditError),
    #[error("Node {0} was not found")]
    NodeNotFound(NodeId),
    #[error("Failed to update the menu: {0}")]
    Menu(String),
    #[error("Failed to open the window: {0}")]
    Window(String),
    #[error(transparent)]
    NewNodeSet(#[from] NewNodeSetError),
    #[error("This NodeSet has not been saved yet. Choose where to save it")]
    NotSavedYet,
    #[error("No reference NodeSet defines {0}")]
    ReferenceNotLoaded(String),
    #[error("Open the NodeSet to import nodes from first")]
    NoImportSource,
    #[error("Copy nodes first")]
    NothingCopied,
    #[error(transparent)]
    CloudLibrary(#[from] CloudLibraryError),
}

/// エラーの種類と、文に埋め込む値（名前と文字列）
type Details = (&'static str, Vec<(&'static str, String)>);

impl Serialize for CommandError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let (code, values) = self.details();
        let mut map = serializer.serialize_map(Some(values.len() + 2))?;
        map.serialize_entry("code", code)?;
        for (name, value) in &values {
            map.serialize_entry(name, value)?;
        }
        map.serialize_entry("message", &self.to_string())?;
        map.end()
    }
}

impl CommandError {
    fn details(&self) -> Details {
        match self {
            Self::Io { path, source } => ("readFailed", file_values(path, source)),
            Self::Write { path, source } => ("writeFailed", file_values(path, source)),
            Self::Xml(err) => xml_details(err),
            Self::NoDocument => ("noDocument", vec![]),
            Self::Edit(err) => edit_details(err),
            Self::NodeNotFound(node_id) => ("nodeNotFound", node(node_id)),
            Self::Menu(detail) => ("menuFailed", vec![("detail", detail.clone())]),
            Self::Window(detail) => ("windowFailed", vec![("detail", detail.clone())]),
            Self::NewNodeSet(err) => new_nodeset_details(err),
            Self::NotSavedYet => ("notSavedYet", vec![]),
            Self::ReferenceNotLoaded(uri) => ("referenceNotLoaded", vec![("uri", uri.clone())]),
            Self::NoImportSource => ("noImportSource", vec![]),
            Self::NothingCopied => ("nothingCopied", vec![]),
            Self::CloudLibrary(err) => cloud_details(err),
        }
    }
}

fn node(node_id: &NodeId) -> Vec<(&'static str, String)> {
    vec![("nodeId", node_id.to_string())]
}

/// ファイルの読み書きに失敗した理由（よくあるものは Frontend が訳す）と OS のメッセージ
fn file_values(path: &str, source: &std::io::Error) -> Vec<(&'static str, String)> {
    let reason = match source.kind() {
        std::io::ErrorKind::NotFound => "notFound",
        std::io::ErrorKind::PermissionDenied => "permissionDenied",
        _ => "other",
    };
    vec![
        ("path", path.to_string()),
        ("reason", reason.to_string()),
        ("detail", source.to_string()),
    ]
}

fn xml_details(err: &XmlError) -> Details {
    match err {
        XmlError::EmptyContent => ("emptyContent", vec![]),
        XmlError::Malformed(detail) => ("malformedXml", vec![("detail", detail.clone())]),
        XmlError::UnexpectedRoot(element) => ("unexpectedRoot", vec![("element", element.clone())]),
        XmlError::NotModelDesign(element) => ("notModelDesign", vec![("element", element.clone())]),
        XmlError::MissingAttribute { element, attribute } => (
            "missingAttribute",
            vec![
                ("element", element.clone()),
                ("attribute", attribute.clone()),
            ],
        ),
        XmlError::InvalidAttribute {
            element,
            attribute,
            value,
        } => (
            "invalidAttribute",
            vec![
                ("element", element.clone()),
                ("attribute", attribute.clone()),
                ("value", value.clone()),
            ],
        ),
        XmlError::Domain(DomainError::InvalidNodeId(value)) => {
            ("invalidNodeId", vec![("value", value.clone())])
        }
        XmlError::Domain(DomainError::InvalidQualifiedName(value)) => {
            ("invalidQualifiedName", vec![("value", value.clone())])
        }
    }
}

fn edit_details(err: &EditError) -> Details {
    let reference = |code, node_id: &NodeId, reference_type: &String, target: &NodeId| {
        (
            code,
            vec![
                ("nodeId", node_id.to_string()),
                ("referenceType", reference_type.clone()),
                ("target", target.to_string()),
            ],
        )
    };
    match err {
        EditError::DuplicateNodeId(id) => ("duplicateNodeId", node(id)),
        EditError::NodeNotFound(id) => ("nodeNotFound", node(id)),
        EditError::ParentNotFound(id) => ("parentNotFound", node(id)),
        EditError::NothingToUndo => ("nothingToUndo", vec![]),
        EditError::NothingToRedo => ("nothingToRedo", vec![]),
        EditError::NoTopLevelPlacement(node_class) => (
            "noTopLevelPlacement",
            vec![("nodeClass", format!("{node_class:?}"))],
        ),
        EditError::NotAVariable(id) => ("notAVariable", node(id)),
        EditError::NotAType(id) => ("notAType", node(id)),
        EditError::AbstractType(id) => ("abstractType", node(id)),
        EditError::NoDefaultBrowseName(id) => ("noDefaultBrowseName", node(id)),
        EditError::InvalidSamplingInterval(value) => {
            ("invalidSamplingInterval", vec![("value", value.clone())])
        }
        EditError::InvalidRole(role) => ("invalidRole", vec![("role", role.clone())]),
        EditError::DuplicateRole(role) => ("duplicateRole", vec![("role", role.clone())]),
        EditError::TranslationNeedsLocale => ("translationNeedsLocale", vec![]),
        EditError::NoOwnNamespace => ("noOwnNamespace", vec![]),
        EditError::DuplicateLocale(locale) => ("duplicateLocale", vec![("locale", locale.clone())]),
        EditError::NotAnObject(id) => ("notAnObject", node(id)),
        EditError::NotAStateMachine(id) => ("notAStateMachine", node(id)),
        EditError::NotAState(id) => ("notAState", node(id)),
        EditError::InitialStateExists(id) => ("initialStateExists", node(id)),
        EditError::NumberInUse(number) => ("numberInUse", vec![("number", number.to_string())]),
        EditError::ChildNameInUse(name) => ("childNameInUse", vec![("browseName", name.clone())]),
        EditError::NotAnEventType(id) => ("notAnEventType", node(id)),
        EditError::NotAnInstance(id) => ("notAnInstance", node(id)),
        EditError::MemberNotFound {
            node_id,
            browse_name,
        } => (
            "memberNotFound",
            vec![
                ("nodeId", node_id.to_string()),
                ("browseName", browse_name.clone()),
            ],
        ),
        EditError::MemberAlreadyExists {
            node_id,
            browse_name,
        } => (
            "memberAlreadyExists",
            vec![
                ("nodeId", node_id.to_string()),
                ("browseName", browse_name.clone()),
            ],
        ),
        EditError::PlaceholderNeedsName(name) => {
            ("placeholderNeedsName", vec![("browseName", name.clone())])
        }
        EditError::SupertypeCycle(id) => ("supertypeCycle", node(id)),
        EditError::SupertypeClassMismatch { node_id, supertype } => (
            "supertypeClassMismatch",
            vec![
                ("nodeId", node_id.to_string()),
                ("supertype", supertype.to_string()),
            ],
        ),
        EditError::NamespaceNotInModel(uri) => ("namespaceNotInModel", vec![("uri", uri.clone())]),
        EditError::NotAMethod(id) => ("notAMethod", node(id)),
        EditError::EmptyArgumentName => ("emptyArgumentName", vec![]),
        EditError::DuplicateArgumentName(name) => {
            ("duplicateArgumentName", vec![("name", name.clone())])
        }
        EditError::InvalidDataType(data_type) => {
            ("invalidDataType", vec![("dataType", data_type.clone())])
        }
        EditError::NotADataType(id) => ("notADataType", node(id)),
        EditError::NoDefinition(id) => ("noDefinition", node(id)),
        EditError::EmptyFieldName => ("emptyFieldName", vec![]),
        EditError::DuplicateFieldName(name) => ("duplicateFieldName", vec![("name", name.clone())]),
        EditError::MissingFieldValue(name) => ("missingFieldValue", vec![("name", name.clone())]),
        EditError::DuplicateFieldValue(value) => {
            ("duplicateFieldValue", vec![("value", value.to_string())])
        }
        EditError::EnumStringsNeedSequentialValues => ("enumStringsNeedSequentialValues", vec![]),
        EditError::EmptyDataType => ("emptyDataType", vec![]),
        EditError::InvalidValueRank(rank) => {
            ("invalidValueRank", vec![("valueRank", rank.to_string())])
        }
        EditError::InvalidArrayDimensions(value) => {
            ("invalidArrayDimensions", vec![("value", value.clone())])
        }
        EditError::UnsupportedValue(data_type)
        | EditError::InvalidValue(VariantError::UnsupportedType(data_type)) => {
            ("unsupportedValue", vec![("dataType", data_type.clone())])
        }
        EditError::InvalidValue(VariantError::InvalidValue { type_name, value }) => (
            "invalidValue",
            vec![("typeName", type_name.clone()), ("value", value.clone())],
        ),
        EditError::TargetNotFound(id) => ("targetNotFound", node(id)),
        EditError::EmptyReferenceType => ("emptyReferenceType", vec![]),
        EditError::EmptySelection => ("emptySelection", vec![]),
        EditError::CannotMove(id) => ("cannotMove", node(id)),
        EditError::MoveIntoOwnSubtree(id) => ("moveIntoOwnSubtree", node(id)),
        EditError::CannotPasteInto(id) => ("cannotPasteInto", node(id)),
        EditError::DuplicateReference {
            node_id,
            reference_type,
            target,
        } => reference("duplicateReference", node_id, reference_type, target),
        EditError::ReferenceNotFound {
            node_id,
            reference_type,
            target,
        } => reference("referenceNotFound", node_id, reference_type, target),
        EditError::InvalidNamespaceUri(err) => new_nodeset_details(err),
        EditError::Csv(CsvError::Empty) => ("csvEmpty", vec![]),
        EditError::Csv(CsvError::MissingColumn(column)) => {
            ("csvMissingColumn", vec![("column", column.to_string())])
        }
        EditError::Csv(CsvError::UnterminatedQuote(line)) => {
            ("csvUnterminatedQuote", vec![("line", line.to_string())])
        }
        EditError::NoNodesToAdd => ("noNodesToAdd", vec![]),
        EditError::NoNodeIdsToAssign => ("noNodeIdsToAssign", vec![]),
        EditError::DuplicateNamespaceUri(uri) => {
            ("duplicateNamespaceUri", vec![("uri", uri.clone())])
        }
        EditError::NamespaceInUse { index, uri } => (
            "namespaceInUse",
            vec![("index", index.to_string()), ("uri", uri.clone())],
        ),
        EditError::EmptyModelUri => ("emptyModelUri", vec![]),
        EditError::UnknownModelUri(uri) => ("unknownModelUri", vec![("uri", uri.clone())]),
        EditError::DuplicateModelUri(uri) => ("duplicateModelUri", vec![("uri", uri.clone())]),
        EditError::InvalidPublicationDate(value) => {
            ("invalidPublicationDate", vec![("value", value.clone())])
        }
        EditError::NodeIdOutsideModel(id) => ("nodeIdOutsideModel", node(id)),
        EditError::NotNumericNodeId(id) => ("notNumericNodeId", node(id)),
        EditError::NoFreeNumbers(id) => ("noFreeNumbers", node(id)),
        EditError::NotATypeNode(id) => ("notATypeNode", node(id)),
        EditError::NoModellingRule(id) => ("noModellingRule", node(id)),
        EditError::SymmetricWithInverseName(id) => ("symmetricWithInverseName", node(id)),
        EditError::LowAboveHigh { name, low, high } => (
            "lowAboveHigh",
            vec![
                ("name", name.clone()),
                ("low", low.clone()),
                ("high", high.clone()),
            ],
        ),
    }
}

fn new_nodeset_details(err: &NewNodeSetError) -> Details {
    match err {
        NewNodeSetError::EmptyNamespaceUri => ("emptyNamespaceUri", vec![]),
        NewNodeSetError::ReservedNamespaceUri => (
            "reservedNamespaceUri",
            vec![("uri", OPC_UA_NAMESPACE_URI.to_string())],
        ),
    }
}

fn cloud_details(err: &CloudLibraryError) -> Details {
    let detail = |text: &String| vec![("detail", text.clone())];
    let identifier = |id: &i64| vec![("identifier", id.to_string())];
    match err {
        CloudLibraryError::NoApiKey => ("cloudNoApiKey", vec![]),
        CloudLibraryError::Unauthorized => ("cloudUnauthorized", vec![]),
        CloudLibraryError::NotFound(id) => ("cloudNotFound", identifier(id)),
        CloudLibraryError::Status(status) => ("cloudStatus", vec![("status", status.to_string())]),
        CloudLibraryError::Connection(text) => ("cloudConnection", detail(text)),
        CloudLibraryError::InvalidResponse(text) => ("cloudInvalidResponse", detail(text)),
        CloudLibraryError::NoNodeSetXml(id) => ("cloudNoNodeSetXml", identifier(id)),
        CloudLibraryError::KeyStore(text) => ("cloudKeyStore", detail(text)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{DomainError, NodeClass};
    use crate::xml::variant::VariantError;
    use serde_json::{json, Value};
    use std::io::ErrorKind;

    fn id(text: &str) -> NodeId {
        text.parse().unwrap()
    }

    fn payload(err: impl Into<CommandError>) -> Value {
        serde_json::to_value(err.into()).unwrap()
    }

    #[test]
    fn carries_a_code_the_values_and_the_english_message() {
        assert_eq!(
            payload(EditError::DuplicateReference {
                node_id: id("ns=1;i=1"),
                reference_type: "Organizes".into(),
                target: id("ns=1;i=2"),
            }),
            json!({
                "code": "duplicateReference",
                "nodeId": "ns=1;i=1",
                "referenceType": "Organizes",
                "target": "ns=1;i=2",
                "message": "ns=1;i=1 already has a Organizes reference to ns=1;i=2",
            })
        );
        assert_eq!(
            payload(CommandError::NoDocument),
            json!({ "code": "noDocument", "message": "No NodeSet is open" })
        );
    }

    #[test]
    fn file_errors_tell_why_they_failed() {
        let io = |kind| CommandError::Io {
            path: "/tmp/a.xml".into(),
            source: std::io::Error::new(kind, "boom"),
        };
        assert_eq!(
            payload(io(ErrorKind::NotFound)),
            json!({
                "code": "readFailed",
                "path": "/tmp/a.xml",
                "reason": "notFound",
                "detail": "boom",
                "message": "Failed to read /tmp/a.xml: boom",
            })
        );
        assert_eq!(
            payload(io(ErrorKind::PermissionDenied))["reason"],
            "permissionDenied"
        );
        assert_eq!(payload(io(ErrorKind::Other))["reason"], "other");
        let write = CommandError::Write {
            path: "/tmp/b.xml".into(),
            source: std::io::Error::new(ErrorKind::PermissionDenied, "denied"),
        };
        assert_eq!(
            payload(write),
            json!({
                "code": "writeFailed",
                "path": "/tmp/b.xml",
                "reason": "permissionDenied",
                "detail": "denied",
                "message": "Failed to write /tmp/b.xml: denied",
            })
        );
    }

    /// `code` と、`message` 以外に渡す値
    fn code_and_values(err: impl Into<CommandError>) -> (String, Value) {
        let mut value = payload(err);
        let object = value.as_object_mut().unwrap();
        assert!(object.remove("message").unwrap().is_string());
        let code = object.remove("code").unwrap().as_str().unwrap().to_string();
        (code, value)
    }

    #[test]
    fn every_error_has_its_own_code() {
        let node = || id("ns=1;i=7");
        let cases: Vec<(CommandError, &str, Value)> = vec![
            (CommandError::NotSavedYet, "notSavedYet", json!({})),
            (CommandError::NoImportSource, "noImportSource", json!({})),
            (CommandError::NothingCopied, "nothingCopied", json!({})),
            (
                CloudLibraryError::NoApiKey.into(),
                "cloudNoApiKey",
                json!({}),
            ),
            (
                CloudLibraryError::Unauthorized.into(),
                "cloudUnauthorized",
                json!({}),
            ),
            (
                CloudLibraryError::NotFound(7).into(),
                "cloudNotFound",
                json!({ "identifier": "7" }),
            ),
            (
                CloudLibraryError::Status(500).into(),
                "cloudStatus",
                json!({ "status": "500" }),
            ),
            (
                CloudLibraryError::Connection("offline".into()).into(),
                "cloudConnection",
                json!({ "detail": "offline" }),
            ),
            (
                CloudLibraryError::InvalidResponse("eof".into()).into(),
                "cloudInvalidResponse",
                json!({ "detail": "eof" }),
            ),
            (
                CloudLibraryError::NoNodeSetXml(7).into(),
                "cloudNoNodeSetXml",
                json!({ "identifier": "7" }),
            ),
            (
                CloudLibraryError::KeyStore("locked".into()).into(),
                "cloudKeyStore",
                json!({ "detail": "locked" }),
            ),
            (EditError::NoNodesToAdd.into(), "noNodesToAdd", json!({})),
            (
                EditError::NoNodeIdsToAssign.into(),
                "noNodeIdsToAssign",
                json!({}),
            ),
            (
                EditError::Csv(CsvError::Empty).into(),
                "csvEmpty",
                json!({}),
            ),
            (
                EditError::Csv(CsvError::MissingColumn("BrowseName")).into(),
                "csvMissingColumn",
                json!({ "column": "BrowseName" }),
            ),
            (
                EditError::Csv(CsvError::UnterminatedQuote(4)).into(),
                "csvUnterminatedQuote",
                json!({ "line": "4" }),
            ),
            (
                CommandError::ReferenceNotLoaded("urn:x".into()),
                "referenceNotLoaded",
                json!({ "uri": "urn:x" }),
            ),
            (
                CommandError::NodeNotFound(node()),
                "nodeNotFound",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                CommandError::Menu("gone".into()),
                "menuFailed",
                json!({ "detail": "gone" }),
            ),
            (
                CommandError::Window("no display".into()),
                "windowFailed",
                json!({ "detail": "no display" }),
            ),
            (XmlError::EmptyContent.into(), "emptyContent", json!({})),
            (
                XmlError::Malformed("bad".into()).into(),
                "malformedXml",
                json!({ "detail": "bad" }),
            ),
            (
                XmlError::UnexpectedRoot("X".into()).into(),
                "unexpectedRoot",
                json!({ "element": "X" }),
            ),
            (
                XmlError::NotModelDesign("X".into()).into(),
                "notModelDesign",
                json!({ "element": "X" }),
            ),
            (
                XmlError::MissingAttribute {
                    element: "UAObject".into(),
                    attribute: "NodeId".into(),
                }
                .into(),
                "missingAttribute",
                json!({ "element": "UAObject", "attribute": "NodeId" }),
            ),
            (
                XmlError::InvalidAttribute {
                    element: "UAVariable".into(),
                    attribute: "ValueRank".into(),
                    value: "x".into(),
                }
                .into(),
                "invalidAttribute",
                json!({ "element": "UAVariable", "attribute": "ValueRank", "value": "x" }),
            ),
            (
                XmlError::Domain(DomainError::InvalidNodeId("q".into())).into(),
                "invalidNodeId",
                json!({ "value": "q" }),
            ),
            (
                XmlError::Domain(DomainError::InvalidQualifiedName("q".into())).into(),
                "invalidQualifiedName",
                json!({ "value": "q" }),
            ),
            (
                EditError::DuplicateNodeId(node()).into(),
                "duplicateNodeId",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                EditError::NodeNotFound(node()).into(),
                "nodeNotFound",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                EditError::ParentNotFound(node()).into(),
                "parentNotFound",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (EditError::NothingToUndo.into(), "nothingToUndo", json!({})),
            (EditError::NothingToRedo.into(), "nothingToRedo", json!({})),
            (
                EditError::NoTopLevelPlacement(NodeClass::Method).into(),
                "noTopLevelPlacement",
                json!({ "nodeClass": "Method" }),
            ),
            (
                EditError::NotAVariable(node()).into(),
                "notAVariable",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                EditError::NotAType(node()).into(),
                "notAType",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                EditError::NoDefaultBrowseName(node()).into(),
                "noDefaultBrowseName",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                EditError::InvalidSamplingInterval("fast".into()).into(),
                "invalidSamplingInterval",
                json!({ "value": "fast" }),
            ),
            (
                EditError::InvalidRole("Nobody".into()).into(),
                "invalidRole",
                json!({ "role": "Nobody" }),
            ),
            (
                EditError::DuplicateRole("i=15680".into()).into(),
                "duplicateRole",
                json!({ "role": "i=15680" }),
            ),
            (
                EditError::TranslationNeedsLocale.into(),
                "translationNeedsLocale",
                json!({}),
            ),
            (
                EditError::NoOwnNamespace.into(),
                "noOwnNamespace",
                json!({}),
            ),
            (
                EditError::DuplicateLocale("ja".into()).into(),
                "duplicateLocale",
                json!({ "locale": "ja" }),
            ),
            (
                EditError::NotAnEventType(node()).into(),
                "notAnEventType",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                EditError::NotAStateMachine(node()).into(),
                "notAStateMachine",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                EditError::NotAState(node()).into(),
                "notAState",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                EditError::InitialStateExists(node()).into(),
                "initialStateExists",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                EditError::NumberInUse(3).into(),
                "numberInUse",
                json!({ "number": "3" }),
            ),
            (
                EditError::ChildNameInUse("1:Idle".into()).into(),
                "childNameInUse",
                json!({ "browseName": "1:Idle" }),
            ),
            (
                EditError::NotAnObject(node()).into(),
                "notAnObject",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                EditError::NotAnInstance(node()).into(),
                "notAnInstance",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                EditError::MemberNotFound {
                    node_id: node(),
                    browse_name: "1:Flow".into(),
                }
                .into(),
                "memberNotFound",
                json!({ "nodeId": "ns=1;i=7", "browseName": "1:Flow" }),
            ),
            (
                EditError::MemberAlreadyExists {
                    node_id: node(),
                    browse_name: "1:Flow".into(),
                }
                .into(),
                "memberAlreadyExists",
                json!({ "nodeId": "ns=1;i=7", "browseName": "1:Flow" }),
            ),
            (
                EditError::PlaceholderNeedsName("1:<Axis>".into()).into(),
                "placeholderNeedsName",
                json!({ "browseName": "1:<Axis>" }),
            ),
            (
                EditError::SupertypeCycle(node()).into(),
                "supertypeCycle",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                EditError::SupertypeClassMismatch {
                    node_id: node(),
                    supertype: NodeId::numeric(1, 8),
                }
                .into(),
                "supertypeClassMismatch",
                json!({ "nodeId": "ns=1;i=7", "supertype": "ns=1;i=8" }),
            ),
            (
                EditError::AbstractType(node()).into(),
                "abstractType",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                EditError::NamespaceNotInModel("urn:vendor".into()).into(),
                "namespaceNotInModel",
                json!({ "uri": "urn:vendor" }),
            ),
            (
                EditError::NotAMethod(node()).into(),
                "notAMethod",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                EditError::EmptyArgumentName.into(),
                "emptyArgumentName",
                json!({}),
            ),
            (
                EditError::DuplicateArgumentName("Speed".into()).into(),
                "duplicateArgumentName",
                json!({ "name": "Speed" }),
            ),
            (
                EditError::InvalidDataType("Speedy".into()).into(),
                "invalidDataType",
                json!({ "dataType": "Speedy" }),
            ),
            (
                EditError::NotADataType(node()).into(),
                "notADataType",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                EditError::NoDefinition(node()).into(),
                "noDefinition",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                EditError::EmptyFieldName.into(),
                "emptyFieldName",
                json!({}),
            ),
            (
                EditError::DuplicateFieldName("X".into()).into(),
                "duplicateFieldName",
                json!({ "name": "X" }),
            ),
            (
                EditError::MissingFieldValue("X".into()).into(),
                "missingFieldValue",
                json!({ "name": "X" }),
            ),
            (
                EditError::DuplicateFieldValue(3).into(),
                "duplicateFieldValue",
                json!({ "value": "3" }),
            ),
            (
                EditError::EnumStringsNeedSequentialValues.into(),
                "enumStringsNeedSequentialValues",
                json!({}),
            ),
            (EditError::EmptyDataType.into(), "emptyDataType", json!({})),
            (
                EditError::InvalidValueRank(-9).into(),
                "invalidValueRank",
                json!({ "valueRank": "-9" }),
            ),
            (
                EditError::InvalidArrayDimensions("a".into()).into(),
                "invalidArrayDimensions",
                json!({ "value": "a" }),
            ),
            (
                EditError::UnsupportedValue("Guid".into()).into(),
                "unsupportedValue",
                json!({ "dataType": "Guid" }),
            ),
            (
                EditError::InvalidValue(VariantError::InvalidValue {
                    type_name: "Int32".into(),
                    value: "x".into(),
                })
                .into(),
                "invalidValue",
                json!({ "typeName": "Int32", "value": "x" }),
            ),
            (
                EditError::InvalidValue(VariantError::UnsupportedType("Guid".into())).into(),
                "unsupportedValue",
                json!({ "dataType": "Guid" }),
            ),
            (
                EditError::TargetNotFound(node()).into(),
                "targetNotFound",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                EditError::EmptyReferenceType.into(),
                "emptyReferenceType",
                json!({}),
            ),
            (
                EditError::EmptySelection.into(),
                "emptySelection",
                json!({}),
            ),
            (
                EditError::CannotMove(node()).into(),
                "cannotMove",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                EditError::MoveIntoOwnSubtree(node()).into(),
                "moveIntoOwnSubtree",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                EditError::CannotPasteInto(node()).into(),
                "cannotPasteInto",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                EditError::ReferenceNotFound {
                    node_id: node(),
                    reference_type: "HasComponent".into(),
                    target: id("ns=1;i=8"),
                }
                .into(),
                "referenceNotFound",
                json!({ "nodeId": "ns=1;i=7", "referenceType": "HasComponent", "target": "ns=1;i=8" }),
            ),
            (
                EditError::InvalidNamespaceUri(NewNodeSetError::EmptyNamespaceUri).into(),
                "emptyNamespaceUri",
                json!({}),
            ),
            (
                EditError::InvalidNamespaceUri(NewNodeSetError::ReservedNamespaceUri).into(),
                "reservedNamespaceUri",
                json!({ "uri": "http://opcfoundation.org/UA/" }),
            ),
            (
                EditError::DuplicateNamespaceUri("urn:a".into()).into(),
                "duplicateNamespaceUri",
                json!({ "uri": "urn:a" }),
            ),
            (
                EditError::NamespaceInUse {
                    index: 2,
                    uri: "urn:a".into(),
                }
                .into(),
                "namespaceInUse",
                json!({ "index": "2", "uri": "urn:a" }),
            ),
            (EditError::EmptyModelUri.into(), "emptyModelUri", json!({})),
            (
                EditError::UnknownModelUri("urn:a".into()).into(),
                "unknownModelUri",
                json!({ "uri": "urn:a" }),
            ),
            (
                EditError::DuplicateModelUri("urn:a".into()).into(),
                "duplicateModelUri",
                json!({ "uri": "urn:a" }),
            ),
            (
                EditError::InvalidPublicationDate("soon".into()).into(),
                "invalidPublicationDate",
                json!({ "value": "soon" }),
            ),
            (
                EditError::NodeIdOutsideModel(node()).into(),
                "nodeIdOutsideModel",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                EditError::NotNumericNodeId(node()).into(),
                "notNumericNodeId",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                EditError::NoFreeNumbers(node()).into(),
                "noFreeNumbers",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                EditError::NotATypeNode(node()).into(),
                "notATypeNode",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                EditError::NoModellingRule(node()).into(),
                "noModellingRule",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                EditError::SymmetricWithInverseName(node()).into(),
                "symmetricWithInverseName",
                json!({ "nodeId": "ns=1;i=7" }),
            ),
            (
                EditError::LowAboveHigh {
                    name: "EURange".into(),
                    low: "5".into(),
                    high: "1".into(),
                }
                .into(),
                "lowAboveHigh",
                json!({ "name": "EURange", "low": "5", "high": "1" }),
            ),
            (
                NewNodeSetError::EmptyNamespaceUri.into(),
                "emptyNamespaceUri",
                json!({}),
            ),
            (
                NewNodeSetError::ReservedNamespaceUri.into(),
                "reservedNamespaceUri",
                json!({ "uri": "http://opcfoundation.org/UA/" }),
            ),
        ];
        for (err, code, values) in cases {
            let message = err.to_string();
            assert_eq!(
                code_and_values(err),
                (code.to_string(), values),
                "{message}"
            );
        }
    }
}
