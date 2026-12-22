//! The published dumps of the Aquarius firmware, by chip, size and SHA-1.
//!
//! The names and checksums are those of MAME's ROM set `aquarius`.
//! `emu198x-shell` finds a chip by them whatever its file is called, on its own
//! or in a set's zip.

use emu198x_shell::{DumpPart, KnownFirmware};

use crate::profiles::{BIOS_FIRMWARE_ID, CHAR_FIRMWARE_ID, Model};

/// BASIC revision S2 first, then S1.
const KNOWN: &[KnownFirmware] = &[
    KnownFirmware::new(
        BIOS_FIRMWARE_ID,
        &[DumpPart::whole(
            "aq_s2.u2",
            0x2000,
            "02c8ee11e911d1aa346812492d14284b6870cb3e",
        )],
    ),
    KnownFirmware::new(
        BIOS_FIRMWARE_ID,
        &[DumpPart::whole(
            "aq.u2",
            0x2000,
            "58019da049b611a07adc6456cc9d77d92423d62a",
        )],
    ),
    KnownFirmware::new(
        CHAR_FIRMWARE_ID,
        &[DumpPart::whole(
            "aq2.u5",
            0x800,
            "3588c0267c67dfbbda615bcf8dc3d3a5c5bd815a",
        )],
    ),
];

pub(crate) const fn known_firmware(model: Model) -> &'static [KnownFirmware] {
    match model {
        Model::Aquarius | Model::AquariusPal => KNOWN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_dump_is_for_an_image_its_model_takes() {
        for model in Model::ALL {
            let sources = model.firmware_sources();
            for entry in known_firmware(model) {
                assert!(
                    sources.iter().any(|source| source.id == entry.id),
                    "{model:?}: {}",
                    entry.id
                );
                assert_eq!(
                    entry.image_size(),
                    if entry.id == CHAR_FIRMWARE_ID {
                        0x800
                    } else {
                        0x2000
                    },
                    "{model:?}: {}",
                    entry.id
                );
                for part in entry.parts {
                    assert!(part.offset + part.length <= part.size, "{}", part.chip);
                    assert_eq!(part.sha1.len(), 40, "{}", part.chip);
                }
            }
        }
    }
}
