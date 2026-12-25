pub mod access;
pub mod addin;
pub mod aliases;
pub mod analog;
pub mod argument;
pub mod binary_schema;
pub mod clipboard;
pub mod cloud_library;
pub mod csv_nodes;
pub mod data_type;
pub mod defaults;
pub mod definition;
pub mod design_notes;
pub mod diff;
pub mod editor;
pub mod events;
pub mod export;
pub mod graph;
pub mod hierarchy;
pub mod import;
pub mod instantiate;
mod lookup;
pub mod members;
pub mod metadata;
pub mod method_arguments;
pub mod model_compiler;
pub mod model_design;
pub mod model_info;
pub mod namespace_metadata;
pub mod network;
pub mod new_nodeset;
pub mod node;
pub mod node_id;
pub mod nodeset;
pub mod overview;
pub mod property;
mod reference_type;
pub mod references;
pub mod release_filter;
pub mod renumber;
pub mod schema;
mod standard_ids;
pub mod state_machine;
pub mod subset;
pub mod subtree;
pub mod supertype;
pub mod type_attributes;
pub mod type_members;
pub mod units;
pub mod validation;
pub mod validation_options;
pub mod value;
mod xml_prefixes;

use thiserror::Error;

pub use access::AccessAttributes;
pub use aliases::with_standard_aliases;
pub use argument::Argument;
pub use binary_schema::export_binary_schema;
pub use clipboard::CopiedNodes;
pub use csv_nodes::{plan_csv_nodes, CsvError, CsvProblem, CsvRow};
pub use data_type::{DataTypeDefinition, DataTypeField};
pub use definition::{definition_kind, definition_kinds, DefinitionKind};
pub use design_notes::{design_notes, DesignNotes};
pub use diff::{diff_nodesets, AttributeChange, DiffKind, NodeDiff};
pub use editor::{Edit, EditError, EditorView, NodeSetEditor, ParentLink, ValueEdit};
pub use export::{export_nodes, export_nodes_with_references, ExportFormat};
pub use graph::{reference_graph, reference_type_name, GraphEdge, GraphNode, ReferenceGraph};
pub use hierarchy::{
    build_tree, build_tree_with_references, is_hierarchical_reference_type, TreeItem,
};
pub use members::{available_members, AvailableMember, MemberChoice};
pub use metadata::NodeMetadata;
pub use method_arguments::{method_arguments, ArgumentDirection, MethodArguments};
pub use model_compiler::{
    export_node_id_csv, plan_node_id_assignment, AssignedNodeId, NodeIdAssignment, NodeIdConflict,
};
pub use network::{network_graph, NetworkEdge, NetworkGraph, NetworkNode};
pub use new_nodeset::{new_nodeset, NewNodeSetError, OPC_UA_NAMESPACE_URI};
pub use node::{
    LocalizedText, NodeBase, NodeClass, QualifiedName, Reference, ReleaseStatus, RolePermission,
    UADataType, UAMethod, UANode, UAObject, UAObjectType, UAReferenceType, UAVariable,
    UAVariableType, XmlExtras,
};
pub use node_id::{Identifier, NodeId};
pub use nodeset::{Alias, ModelTableEntry, NodeSet};
pub use overview::{NodeSetOverview, ReportedIssue};
pub use references::{
    MissingModel, ReferenceLibrary, ReferenceNodeSet, ReferenceSummary, ReferenceView,
};
pub use state_machine::{state_machine_view, StateMachineView, StateView, TransitionView};
pub use type_members::{
    inherited_members, type_details, type_hierarchy, InheritedMember, TypeDetails, TypeTreeItem,
};
pub use units::{unece_units, EuInformation, Range};
pub use validation::{validate, validate_with, ValidationIssue};
pub use validation_options::{RuleSetting, Severity, ValidationOptions, ValidationRule};
pub use value::{value_view, ValueView};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum DomainError {
    #[error("Invalid NodeId format: {0}")]
    InvalidNodeId(String),
    #[error("Invalid QualifiedName format: {0}")]
    InvalidQualifiedName(String),
}
