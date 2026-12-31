//! A mod that is only in memory, which gives a borg made from one of the disc.

use std::sync::Arc;

use capsule_content::library::{ContentLibrary, ContentPaths};
use capsule_content::modification::{CarriedModification, CarriedReach};

/// The name of the mod.
pub const MOD: &str = "prize";
/// The borg.
pub const PRIZE: &str = "prize_borg";
/// The dye of the borg, which nothing the player keeps names.
pub const DYE: &str = "prize_dye";
/// The files of the mod.
pub const FILES: [(&str, &str); 3] = [
    ("mod.toml", "id = 'prize'\nname = 'Prize'\nversion = '1.0'"),
    (
        "content/borgs/prize_borg.toml",
        "based_on = 'pl0615'\nname = { en = 'PRIZE' }\nname_pictures = { remove = true }\n[icon.scene]\ndye = 'prize_dye'",
    ),
    (
        "content/dyes/prize_dye.toml",
        "[[changes]]\nhues = [325.0, 25.0]\nturn = 90.0",
    ),
];

/// The mod, as somebody has won it.
pub fn prize() -> Arc<CarriedModification> {
    reaching(CarriedReach::Additions)
}

/// The mod, as everybody has it.
pub fn gift() -> Arc<CarriedModification> {
    reaching(CarriedReach::Everything)
}

fn reaching(reach: CarriedReach) -> Arc<CarriedModification> {
    let files = FILES.map(|(path, content)| (path.to_owned(), content.as_bytes().to_owned()));
    Arc::new(CarriedModification::new(files.into(), reach).expect("a valid mod"))
}

/// The same content with some mods in memory.
pub fn carrying(library: &ContentLibrary, carried: &[Arc<CarriedModification>]) -> ContentLibrary {
    let paths = ContentPaths {
        carried: carried.to_vec(),
        ..library.paths.clone()
    };
    ContentLibrary::load(&paths).expect("a mod in memory is usable")
}
