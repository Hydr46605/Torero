mod definition;
mod option;
mod permission;
mod registration;

pub use definition::{Command, CommandKind};
pub use option::{CommandOption, CommandOptionKind};
pub use permission::PermissionMask;
pub use registration::RegisteredCommand;

/// The complete command list to replace. There is deliberately no default.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scope {
    Global,
    Server(crate::ids::ServerId),
}
