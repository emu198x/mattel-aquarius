//! Mattel Aquarius family metadata and runtime surface.

mod input;
mod known_firmware;
mod machine;
mod profiles;
mod queries;
mod runtime;
mod snapshot;

pub use profiles::{BIOS_FIRMWARE_ID, CHAR_FIRMWARE_ID, Model, TAPE_SLOT, profile_for, profiles};
pub use queries::AquariusSessionQueryProvider;
pub use runtime::AquariusRuntime;

pub use machine::Aquarius;
