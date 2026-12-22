use std::fmt::{Display, Formatter, Result as Written};

/// The code of a rejected configuration (`spec/configuration.md`, `spec/plugins.md`,
/// `spec/workflow.md`, `spec/documents.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Code {
    SettingMisplaced,
    ReadsInvalid,
    SchemaInvalid,
    PackageInvalid,
    PackageUnapproved,
    CapabilityForbidden,
    DependencyMissing,
    OmitWithoutTarget,
    PackageConflict,
    PluginUnknown,
    PluginKind,
    ParamsInvalid,
    Loosens,
    ResolvedInvalid,
    DefinitionMissing,
    OrderCycle,
    LabelTaken,
    ExtensionTaken,
}

impl Code {
    /// The code as the specification writes it.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SettingMisplaced => "setting-misplaced",
            Self::ReadsInvalid => "reads-invalid",
            Self::SchemaInvalid => "schema-invalid",
            Self::PackageInvalid => "package-invalid",
            Self::PackageUnapproved => "package-unapproved",
            Self::CapabilityForbidden => "capability-forbidden",
            Self::DependencyMissing => "dependency-missing",
            Self::OmitWithoutTarget => "omit-without-target",
            Self::PackageConflict => "package-conflict",
            Self::PluginUnknown => "plugin-unknown",
            Self::PluginKind => "plugin-kind",
            Self::ParamsInvalid => "params-invalid",
            Self::Loosens => "loosens",
            Self::ResolvedInvalid => "resolved-invalid",
            Self::DefinitionMissing => "definition-missing",
            Self::OrderCycle => "order-cycle",
            Self::LabelTaken => "label-taken",
            Self::ExtensionTaken => "extension-taken",
        }
    }
}

/// Why a configuration or a package is rejected: its code and a message for people.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// The code.
    pub code: Code,
    /// What failed, with the pointer or the name concerned.
    pub message: String,
}

impl Failure {
    pub(crate) fn new(code: Code, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl Display for Failure {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Written {
        write!(formatter, "{}: {}", self.code.as_str(), self.message)
    }
}

impl std::error::Error for Failure {}
