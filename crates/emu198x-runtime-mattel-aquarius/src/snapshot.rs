//! Postcard-encoded snapshot envelope for the Aquarius runtime.
//!
//! Serialises the **live machine** (CPU, AY PSG, all RAM/ROM including the
//! character-generator ROM, and the framebuffer) so a restore resumes exactly,
//! rather than the old bootstrap envelope that cold-booted from BIOS + cart.
//! Mirrors the Game Boy / Jupiter Ace shape: a borrowing envelope for encode,
//! an owning envelope for decode.
//!
//! A tape in the recorder follows the envelope, with its position. With no tape
//! there is nothing there, so a snapshot from before there was a recorder still
//! loads, and the version has not changed.

use crate::input::ControllerCache;
use crate::machine::Aquarius;
use emu198x_common_mattel_aquarius::{AquariusState, Cassette};
use emu198x_shell::{MachineCore, MachineError, MachineTime};
use serde::{Deserialize, Serialize};

use crate::runtime::AquariusRuntime;

/// Bumped to 4 when the framebuffer gained the border the Aquarius
/// draws. A snapshot carries the live machine, framebuffer included, so a
/// version-3 snapshot holds a 320x192 buffer that a version-4 machine would
/// never allocate.
/// Version 5 preserves the logical held inputs of both hand controllers.
/// Opposing directions share an electrical code with no held direction, so
/// version 4 cannot recover the next-event behaviour and is rejected.
/// Version 6 appends the $FD mapper latch to the machine payload.
const SNAPSHOT_VERSION: u16 = 6;
const LEGACY_VERSION: u16 = 5;

// In v5 the controller cache is the last field: two controllers with five
// Postcard booleans each. Keep the wire size explicit for the v5 reader.
const V5_CONTROLLER_BYTES: usize = 10;

/// Borrowing envelope used during encode — avoids cloning the live machine.
#[derive(Serialize)]
struct AquariusRuntimeSnapshotRef<'a> {
    version: u16,
    time: u64,
    model_id: &'a str,
    machine: Option<&'a Aquarius>,
    controller_cache: ControllerCache,
}

/// Owning envelope used during decode.
#[derive(Deserialize)]
struct AquariusRuntimeSnapshot {
    version: u16,
    time: u64,
    model_id: String,
    machine: Option<AquariusState>,
    controller_cache: ControllerCache,
}

pub(crate) fn encode(runtime: &AquariusRuntime) -> Result<Vec<u8>, MachineError> {
    let snapshot = AquariusRuntimeSnapshotRef {
        version: SNAPSHOT_VERSION,
        time: runtime.time().get(),
        model_id: runtime.model().model_id(),
        machine: runtime.machine(),
        controller_cache: runtime.controller_state(),
    };
    let failed = |reason| MachineError::InvalidSnapshot {
        reason: format!("encode failed: {reason}"),
    };
    let mut bytes = postcard::to_allocvec(&snapshot).map_err(failed)?;
    if runtime.cassette().has_tape() {
        bytes.extend(postcard::to_allocvec(runtime.cassette()).map_err(failed)?);
    }
    Ok(bytes)
}

pub(crate) fn decode(runtime: &mut AquariusRuntime, bytes: &[u8]) -> Result<(), MachineError> {
    let (version, _) = postcard::take_from_bytes::<u16>(bytes).map_err(decode_error)?;
    let (snapshot, cassette): (AquariusRuntimeSnapshot, _) = match version {
        SNAPSHOT_VERSION => {
            let (snapshot, tape) = postcard::take_from_bytes(bytes).map_err(decode_error)?;
            let cassette = if tape.is_empty() {
                Cassette::default()
            } else {
                postcard::from_bytes(tape).map_err(decode_error)?
            };
            (snapshot, cassette)
        }
        LEGACY_VERSION => (decode_v5(bytes)?, Cassette::default()),
        _ => {
            return Err(MachineError::InvalidSnapshot {
                reason: format!(
                    "unsupported snapshot version {version}; expected {LEGACY_VERSION} or {SNAPSHOT_VERSION}"
                ),
            });
        }
    };
    debug_assert_eq!(snapshot.version, version);
    if snapshot.model_id != runtime.model().model_id() {
        return Err(MachineError::InvalidSnapshot {
            reason: format!(
                "snapshot model {} does not match runtime model {}",
                snapshot.model_id,
                runtime.model().model_id()
            ),
        });
    }
    let mut machine = snapshot
        .machine
        .map(|state| Aquarius::from_state(state, runtime.model()))
        .transpose()
        .map_err(|reason| MachineError::InvalidSnapshot { reason })?;
    if let Some(machine) = &mut machine {
        machine.cpu_mut().rehydrate_walker_sequence();
    }
    runtime.set_time(MachineTime::new(snapshot.time));
    runtime.set_machine(machine);
    *runtime.cassette_mut() = cassette;
    runtime.set_controller_state(snapshot.controller_cache);
    Ok(())
}

fn decode_error(reason: postcard::Error) -> MachineError {
    MachineError::InvalidSnapshot {
        reason: format!("decode failed: {reason}"),
    }
}

fn decode_v5(bytes: &[u8]) -> Result<AquariusRuntimeSnapshot, MachineError> {
    // Read the Option tag as a bool. A v5 blank snapshot has no machine payload
    // and so still matches the current envelope.
    let ((_, _, _, has_machine), payload) =
        postcard::take_from_bytes::<(u16, u64, &str, bool)>(bytes).map_err(decode_error)?;
    if !has_machine {
        return postcard::from_bytes(bytes).map_err(decode_error);
    }

    let cache_start = bytes.len() - payload.len()
        + payload
            .len()
            .checked_sub(V5_CONTROLLER_BYTES)
            .ok_or_else(|| decode_error(postcard::Error::DeserializeUnexpectedEnd))?;
    let (machine, cache) = bytes.split_at(cache_start);
    let mut migrated = Vec::with_capacity(bytes.len() + 1);
    migrated.extend_from_slice(machine);
    migrated.push(0); // Power-on mapper value (Postcard false).
    migrated.extend_from_slice(cache);
    postcard::from_bytes(&migrated).map_err(decode_error)
}

#[cfg(test)]
mod tests {
    use super::{SNAPSHOT_VERSION, decode};
    use crate::profiles::Model;
    use crate::runtime::AquariusRuntime;
    use emu198x_shell::MachineError;

    #[test]
    fn decode_rejects_future_version_before_payload_decode() {
        let mut runtime = AquariusRuntime::blank(Model::Aquarius);
        let future_version = SNAPSHOT_VERSION + 1;
        let bytes = postcard::to_allocvec(&future_version).expect("future version should encode");

        let err = decode(&mut runtime, &bytes).expect_err("future version should reject");
        match err {
            MachineError::InvalidSnapshot { reason } => {
                assert!(
                    reason.contains(&format!("unsupported snapshot version {future_version}")),
                    "unexpected reason: {reason}"
                );
            }
            other => panic!("expected InvalidSnapshot, got {other:?}"),
        }
    }

    /// Version 2 cannot preserve the accepted Z80 interrupt sequence identity.
    #[test]
    fn decode_rejects_version_2_before_payload_decode() {
        let mut runtime = AquariusRuntime::blank(Model::Aquarius);
        let bytes = postcard::to_allocvec(&2_u16).expect("legacy version should encode");

        let err = decode(&mut runtime, &bytes).expect_err("version 2 should reject");
        match err {
            MachineError::InvalidSnapshot { reason } => {
                assert!(
                    reason.contains("unsupported snapshot version 2"),
                    "unexpected reason: {reason}"
                );
            }
            other => panic!("expected InvalidSnapshot, got {other:?}"),
        }
    }
}
