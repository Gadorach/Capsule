use std::fs;
use std::path::{Path, PathBuf};

use capsule_content::layer::merge;
use serde::Serialize;
use toml::Table;
use toml_edit::ser::ValueSerializer;
use toml_edit::{Array, DocumentMut, Item, TableLike, value};

use super::{BindingChange, BindingDevice, BindingPlace, BindingsError, BoundKey, Control, ControlBindings};
use crate::settings::{SettingsError, read_file, write_file};

const KEYBOARD: &str = "keyboard";
const MOUSE: &str = "mouse";
const GAMEPAD: &str = "gamepad";
const FAMILIES: &str = "families";
const SCREEN: &str = "screen";

/// The keys of the game, completed by those of the player, who also edits the file by hand.
#[derive(Debug, Clone)]
pub struct BindingsFile {
    shipped: Table,
    path: PathBuf,
    own: DocumentMut,
}

impl BindingsFile {
    /// Reads the file of the game, and the one of the player when it exists.
    ///
    /// # Errors
    /// Fails when a file is unreadable or is not a TOML file.
    pub fn open(shipped: &Path, own: PathBuf) -> Result<Self, BindingsError> {
        let text = fs::read_to_string(shipped).map_err(|source| SettingsError::Unreadable {
            path: shipped.to_owned(),
            source,
        })?;
        let shipped = toml::from_str(&text).map_err(|source| BindingsError::Invalid {
            path: shipped.to_owned(),
            source: Box::new(source),
        })?;
        let text = read_file(&own)?.unwrap_or_default();
        let document = text.parse().map_err(|source| BindingsError::Unparsable {
            path: own.clone(),
            source: Box::new(source),
        })?;
        Ok(Self {
            shipped,
            path: own,
            own: document,
        })
    }

    /// The keys to use.
    ///
    /// # Errors
    /// Fails when the file of the player names an unknown key or an unknown control.
    pub fn bindings(&self) -> Result<ControlBindings, BindingsError> {
        let invalid = |source| BindingsError::Invalid {
            path: self.path.clone(),
            source: Box::new(source),
        };
        let mut bindings = self.shipped.clone();
        merge(
            &mut bindings,
            toml::from_str(&self.own.to_string()).map_err(invalid)?,
        );
        bindings.try_into().map_err(invalid)
    }

    /// Changes the keys in the file of the player, and gives those to use from now on.
    ///
    /// # Errors
    /// Fails when the file cannot be written.
    pub fn change(&mut self, change: &BindingChange) -> Result<ControlBindings, BindingsError> {
        let mut changed = self.clone();
        match change {
            BindingChange::Bind { place, key } => changed.bind(place, *key)?,
            BindingChange::Reset(device) => changed.reset(device),
        }
        let bindings = changed.bindings()?;
        write_file(&changed.path, changed.own.to_string())?;
        *self = changed;
        Ok(bindings)
    }

    fn bind(&mut self, place: &BindingPlace, key: Option<BoundKey>) -> Result<(), BindingsError> {
        if key == place.key {
            return Ok(());
        }
        let bindings = self.bindings()?;
        let device = &place.device;
        for control in Control::all() {
            let before = bindings.keys(device, control);
            let mut keys = before.clone();
            if control == place.control {
                replace(&mut keys, place.key, key);
            } else if key.is_some_and(|key| before.contains(&key)) && control.is_rival_of(place.control) {
                replace(&mut keys, key, place.key);
            }
            self.write(device, control, [&before, &keys])?;
        }
        Ok(())
    }

    /// Writes the keys of a control where they have changed.
    fn write(
        &mut self,
        device: &BindingDevice,
        control: Control,
        [before, after]: [&[BoundKey]; 2],
    ) -> Result<(), BindingsError> {
        for section in sections(device) {
            let is_mouse = section.contains(&MOUSE);
            let here = |keys: &[BoundKey]| -> Vec<BoundKey> {
                let keys = keys.iter().copied();
                keys.filter(|key| matches!(key, BoundKey::Mouse(_)) == is_mouse)
                    .collect()
            };
            let keys = here(after);
            if keys == here(before) {
                continue;
            }
            let names = keys.into_iter().map(|key| {
                key.serialize(ValueSerializer::new())
                    .map_err(|source| BindingsError::Unnamed { key, source })
            });
            let names: Array = names.collect::<Result<_, _>>()?;
            let mut names_of_tables = section
                .iter()
                .copied()
                .chain(is_screen(control).then_some(SCREEN));
            let whole: &mut dyn TableLike = self.own.as_table_mut();
            let table = names_of_tables.try_fold(whole, |table, name| {
                let table = table.entry(name).or_insert_with(new_table);
                table.as_table_like_mut()
            });
            let Some(table) = table else {
                return Err(BindingsError::Misshapen {
                    path: self.path.clone(),
                    section: section.join("."),
                });
            };
            table.insert(control.name(), value(names));
        }
        Ok(())
    }

    /// Takes the keys of a device out of the file, whatever else it has about it staying there.
    fn reset(&mut self, device: &BindingDevice) {
        for section in sections(device) {
            let mut table: Option<&mut dyn TableLike> = Some(self.own.as_table_mut());
            for name in section {
                table = table.and_then(|table| table.get_mut(name)?.as_table_like_mut());
            }
            let Some(table) = table else {
                continue;
            };
            table.remove(SCREEN);
            for control in Control::all().filter(|control| !is_screen(*control)) {
                table.remove(control.name());
            }
        }
    }
}

const fn is_screen(control: Control) -> bool {
    matches!(control, Control::Screen(_))
}

/// The tables where the keys of a device are.
fn sections(device: &BindingDevice) -> Vec<Vec<&str>> {
    match device {
        BindingDevice::Keyboard => vec![vec![KEYBOARD], vec![MOUSE]],
        BindingDevice::Gamepad(family) => vec![vec![GAMEPAD, FAMILIES, family]],
    }
}

/// A table that only shows in the file when it has keys of its own.
fn new_table() -> Item {
    let mut table = toml_edit::Table::new();
    table.set_implicit(true);
    Item::Table(table)
}

/// Puts a key where another one is, or at the end when there is none.
fn replace(keys: &mut Vec<BoundKey>, old: Option<BoundKey>, new: Option<BoundKey>) {
    let position = keys.iter().position(|key| Some(*key) == old);
    let new = new.filter(|new| !keys.contains(new));
    match (position, new) {
        (Some(position), Some(new)) => keys[position] = new,
        (Some(position), None) => {
            keys.remove(position);
        }
        (None, Some(new)) => keys.push(new),
        (None, None) => {}
    }
}

#[cfg(test)]
mod tests {
    use capsule_screen::input::ScreenButton;
    use gilrs::Button;
    use winit::event::MouseButton;
    use winit::keyboard::KeyCode;

    use super::*;
    use crate::input::bindings::BattleControl;

    const JUMP: Control = Control::Battle(BattleControl::Jump);
    const ATTACK: Control = Control::Battle(BattleControl::Attack);
    const CONFIRM: Control = Control::Screen(ScreenButton::Confirm);

    /// The file of the game with the one of a player, in a folder of its own.
    fn open(name: &str, own: &str) -> (BindingsFile, PathBuf) {
        let folder = std::env::temp_dir().join(format!("capsule_bindings_{name}_{}", std::process::id()));
        let path = folder.join("controls.toml");
        write_file(&path, own).expect("a file");
        let shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/controls.toml");
        let file = BindingsFile::open(&shipped, path).expect("valid files");
        (file, folder)
    }

    fn bind(control: Control, key: Option<BoundKey>, new: Option<BoundKey>) -> BindingChange {
        let device = match new.or(key) {
            Some(BoundKey::Button(_)) => BindingDevice::Gamepad("playstation".to_owned()),
            _ => BindingDevice::Keyboard,
        };
        let place = BindingPlace { device, control, key };
        BindingChange::Bind { place, key: new }
    }

    #[test]
    fn the_player_only_writes_what_changes() {
        let (file, folder) = open("own", "# mine\n[keyboard]\njump = [\"KeyX\"]\n");
        let bindings = file.bindings().expect("valid bindings");
        fs::remove_dir_all(folder).expect("the folder is removed");
        let keyboard = BindingDevice::Keyboard;
        assert_eq!(bindings.keys(&keyboard, JUMP), [BoundKey::Key(KeyCode::KeyX)]);
        assert!(
            bindings
                .keys(&keyboard, ATTACK)
                .contains(&BoundKey::Mouse(MouseButton::Left))
        );
        assert_eq!(bindings.original_button(ATTACK).as_deref(), Some("B"));
    }

    #[test]
    fn a_new_key_is_exchanged_with_the_control_that_had_it() {
        let (mut file, folder) = open("exchange", "# mine\n");
        let keyboard = BindingDevice::Keyboard;
        let (space, attack) = (BoundKey::Key(KeyCode::Space), BoundKey::Key(KeyCode::KeyJ));
        let bindings = file
            .change(&bind(JUMP, Some(space), Some(attack)))
            .expect("a change");
        assert_eq!(bindings.keys(&keyboard, JUMP), [attack]);
        assert!(bindings.keys(&keyboard, ATTACK).contains(&space));
        assert!(bindings.keys(&keyboard, CONFIRM).contains(&attack));

        let mouse = BoundKey::Mouse(MouseButton::Back);
        file.change(&bind(CONFIRM, None, Some(mouse))).expect("a change");
        let text = fs::read_to_string(&file.path).expect("the file");
        assert!(
            text.contains("# mine") && text.contains("[mouse.screen]") && !text.contains("[mouse]"),
            "{text}"
        );
        let bindings = file
            .change(&BindingChange::Reset(keyboard.clone()))
            .expect("a reset");
        fs::remove_dir_all(folder).expect("the folder is removed");
        assert_eq!(bindings.keys(&keyboard, JUMP), [space]);
        assert!(!bindings.keys(&keyboard, CONFIRM).contains(&mouse));
    }

    #[test]
    fn a_family_of_gamepads_has_its_own_buttons() {
        let (mut file, folder) = open("family", "");
        let change = bind(
            JUMP,
            Some(BoundKey::Button(Button::South)),
            Some(BoundKey::Button(Button::C)),
        );
        let bindings = file.change(&change).expect("a change");
        fs::remove_dir_all(folder).expect("the folder is removed");
        let keys = |family: &str| bindings.gamepad.of(family).keys(JUMP).to_vec();
        assert_eq!(keys("playstation"), [Button::C]);
        assert_eq!(keys("xbox"), [Button::South]);
    }

    #[test]
    fn an_unknown_control_is_refused() {
        let (file, folder) = open("unknown", "[keyboard]\njmup = [\"KeyX\"]\n");
        let refusal = file.bindings();
        fs::remove_dir_all(folder).expect("the folder is removed");
        assert!(matches!(refusal, Err(BindingsError::Invalid { .. })));
    }
}
