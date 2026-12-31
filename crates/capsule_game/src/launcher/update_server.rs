use std::path::Path;

use capsule_content::definition::{DefinitionKind, ServiceDefinition};
use capsule_update::download::UpdateSource;
use capsule_update::placing::GameFolder;
use capsule_update::release::Release;
use tracing::warn;

use crate::online::{meeting_place, server_address};
use crate::settings::OnlineSettings;

/// The server that has the next version of a copy of the game: the one that its release names, or the one that the
/// player has chosen.
///
/// What has been added to the copy or changed in it names none, nor do the mods of the player: whoever names the server
/// chooses the program that is placed.
pub fn update_source(game: &GameFolder, release: &Release, choice: &OnlineSettings) -> Option<UpdateSource> {
    services(game, release).iter().find_map(|service| {
        Some(UpdateSource {
            meeting: meeting_place(choice, service)?,
            server: server_address(choice.server(service)?)?,
        })
    })
}

/// What the files of the release tell of their servers.
fn services(game: &GameFolder, release: &Release) -> Vec<ServiceDefinition> {
    let names = release.files.keys().filter(|name| is_service(name));
    let texts = names.filter_map(|name| {
        let bytes = game.released(release, name);
        let bytes = bytes.inspect_err(|error| warn!(%name, "the file of a service cannot be read: {error}"));
        bytes.ok().flatten()
    });
    texts.filter_map(|text| toml::from_slice(&text).ok()).collect()
}

fn is_service(name: &str) -> bool {
    let folder = Path::new(name).parent().and_then(Path::file_name);
    folder.is_some_and(|folder| folder == DefinitionKind::Service.folder())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::{env, fs, process};

    use capsule_content::definition::ServiceServer;
    use capsule_update::release::{PlatformName, ReleaseFolder, ReleasePlan};

    use super::*;

    const OWN: &str = "content/multiplayer/content/services/online.toml";
    /// The first public key of the examples of RFC 8032, which is not the one of the game.
    const OTHER_KEY: &str = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a";

    /// A copy of the game whose release has the service of the game.
    struct TestedCopy {
        root: PathBuf,
        folder: PathBuf,
        release: Release,
    }

    impl TestedCopy {
        fn new(name: &str) -> Self {
            let root = env::temp_dir().join(format!("capsule_update_server_{name}_{}", process::id()));
            let folder = root.join("game");
            write(&folder.join("capsule.exe"), "a program");
            write(&folder.join(OWN), &own_service());
            let plan = ReleasePlan {
                game: &folder,
                number: "2026.12.30.1".parse().expect("a number"),
                platform: PlatformName::own(),
                program: "capsule.exe".to_owned(),
            };
            let release = ReleaseFolder::new(root.join("updates")).add(&plan);
            Self {
                release: release.expect("a release"),
                root,
                folder,
            }
        }

        fn server(&self, choice: &OnlineSettings) -> Option<String> {
            let source = update_source(&GameFolder::new(self.folder.clone()), &self.release, choice)?;
            Some(format!("{:?}", source.server))
        }
    }

    impl Drop for TestedCopy {
        fn drop(&mut self) {
            // What stays in the folder of the system for such files is not what is tested.
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        fs::write(path, text).expect("a file");
    }

    fn own_service() -> String {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(OWN);
        fs::read_to_string(file).expect("the service of the game")
    }

    fn own_key() -> String {
        let service: ServiceDefinition = toml::from_str(&own_service()).expect("a service");
        service.server.expect("a server").key
    }

    /// The service of the game with another server.
    fn other_service() -> String {
        own_service().replace(&own_key(), OTHER_KEY)
    }

    fn told(key: &str) -> Option<String> {
        let server = ServiceServer {
            key: key.to_owned(),
            places: Vec::new(),
        };
        Some(format!("{:?}", server_address(&server).expect("a valid key")))
    }

    #[test]
    fn the_server_of_the_release_has_the_next_one() {
        let copy = TestedCopy::new("own");
        assert_eq!(copy.server(&OnlineSettings::default()), told(&own_key()));
        // The player meets nobody.
        let alone = OnlineSettings {
            relays: Some(Vec::new()),
            ..OnlineSettings::default()
        };
        assert_eq!(copy.server(&alone), None);
    }

    #[test]
    fn a_mod_that_names_another_server_changes_nothing() {
        let copy = TestedCopy::new("mods");
        // One comes before the one of the game, and the other is in its folder.
        for own in [
            "mods/a_mod/content/services/online.toml",
            "content/multiplayer/content/services/a.toml",
        ] {
            write(&copy.folder.join(own), &other_service());
        }
        assert_eq!(copy.server(&OnlineSettings::default()), told(&own_key()));
        // A mod that takes the place of the one of the game has no server either.
        write(&copy.folder.join(OWN), &other_service());
        assert_eq!(copy.server(&OnlineSettings::default()), None);
    }

    #[test]
    fn the_player_can_choose_a_server() {
        let copy = TestedCopy::new("choice");
        let choice = OnlineSettings {
            server: Some(ServiceServer {
                key: OTHER_KEY.to_owned(),
                places: Vec::new(),
            }),
            ..OnlineSettings::default()
        };
        assert_eq!(copy.server(&choice), told(OTHER_KEY));
    }
}
