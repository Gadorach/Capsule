//! Do the expensive disc import once on a PC. On Vita read the typed battle
//! definitions directly, without constructing the desktop editor's TOML layers.
use anyhow::{Context, Result, ensure};
use capsule_content::asset::{AssetSource, DiscAssets};
use capsule_content::definition::{action::ActionDefinition, borg::BorgDefinition, common::DefinitionId};
use capsule_content::import::RegionProfile;
use capsule_content::import::campaign::{CampaignBindings, CampaignData};
use capsule_content::library::{ContentLibrary, ContentPaths};
use capsule_disc::archive::{AfsArchive, UnnamedArchive};
use capsule_disc::image::DiscImage;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

const VERSION: &str = "CAPSULE-VITA-3";
#[derive(Deserialize)]
struct Bindings {
    campaign: CampaignBindings,
    audio: capsule_content::import::audio::AudioBindings,
}
const RECOVERY_ACTIONS: [(&str, &str); 2] = [
    (
        "knockdown",
        include_str!("../../../content/definitions/actions/knockdown.toml"),
    ),
    (
        "downed",
        include_str!("../../../content/definitions/actions/downed.toml"),
    ),
];

// Older v3 caches contain the actions themselves. Upgrade only an exact
// match for the previous stock action, without rewriting the player's cache.
fn restore_knockdown_protection(cached: &mut ActionDefinition, source: &str) -> Result<()> {
    let mut stock: ActionDefinition = toml::from_str(source)?;
    if let Some(assignment) = stock.enter.0.pop()
        && assignment.0 == "safe_ticks"
        && *cached == stock
    {
        cached.enter.0.push(assignment);
    }
    Ok(())
}

#[derive(serde::Serialize, Deserialize)]
pub struct Entry {
    pub name: String,
    pub forms: Vec<DefinitionId>,
    pub playable: bool,
    offset: u64,
    // Derived at open time, so v3 files and their directory stay unchanged.
    #[serde(skip)]
    length: u64,
}

fn measure_entries(entries: &mut BTreeMap<DefinitionId, Entry>, directory: u64) -> Result<()> {
    let mut records = entries.values_mut().collect::<Vec<_>>();
    records.sort_unstable_by_key(|e| e.offset);
    let mut end = directory;
    for record in records.into_iter().rev() {
        ensure!(
            record.offset >= 8 && record.offset < end,
            "Invalid battle cache record"
        );
        record.length = end - record.offset;
        end = record.offset;
    }
    Ok(())
}

pub struct Index {
    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub collection: BTreeMap<DefinitionId, (u16, [u16; 6])>,
    #[cfg(any(target_os = "vita", feature = "preview"))]
    pub icons: BTreeMap<DefinitionId, usize>,
    normal_costs: BTreeMap<DefinitionId, u16>,
    pub entries: BTreeMap<DefinitionId, Entry>,
    file: std::sync::Mutex<File>,
}

impl Index {
    fn with_forms(mut self) -> Self {
        // BorgSource names shared-archive definitions owner_as_kind.
        // The executable indexes the miniature by kind, never by owner.
        for id in self.entries.keys() {
            let Some((_, kind)) = id.as_str().split_once("_as_") else {
                continue;
            };
            let Ok(kind) = kind.parse::<DefinitionId>() else {
                continue;
            };
            #[cfg(any(target_os = "vita", feature = "preview"))]
            if let Some(&piece) = self.icons.get(&kind) {
                self.icons.insert(id.clone(), piece);
            }
            if let Some(&price) = self.normal_costs.get(&kind) {
                self.normal_costs.insert(id.clone(), price);
            }
        }
        self
    }

    pub fn normal_cost(&self, id: &DefinitionId) -> Result<u32> {
        if let Some(&price) = self.normal_costs.get(id) {
            return Ok(price.into());
        }
        self.borg(id)?
            .energy_cost
            .get("normal")
            .copied()
            .context("Borg cost")
    }

    pub fn borg(&self, id: &DefinitionId) -> Result<BorgDefinition> {
        let entry = self.entries.get(id).context("Missing form")?;
        let mut file = self.file.lock().unwrap_or_else(|e| e.into_inner());
        file.seek(SeekFrom::Start(entry.offset))?;
        // Stock definitions fit in 256 KiB. Read each in one operation,
        // then release the file lock before decoding its nested objects.
        if entry.length <= 256 * 1024 {
            let mut bytes = vec![0; entry.length as usize];
            file.read_exact(&mut bytes)?;
            drop(file);
            return Ok(rmp_serde::from_slice(&bytes)?);
        }
        Ok(rmp_serde::from_read(BufReader::new(
            (&mut *file).take(entry.length),
        ))?)
    }
}

// Named MessagePack fields preserve skipped defaults and non-finite f32 values.
// Stream directly into the typed maps without a second copy of the file.
macro_rules! battle_data {
    ($($field:ident),+) => {
        #[cfg(not(target_os = "vita"))]
        pub fn prepare(paths: &ContentPaths, output: &Path) -> Result<()> {
            use std::io::{BufWriter, Write};
            ensure!(output.extension().is_some_and(|ext| ext=="cvdata"), "Use a .cvdata output file");
            ensure!(!output.exists() || output.canonicalize()? != paths.disc.canonicalize()?, "Output is the disc");
            let lib = ContentLibrary::load(paths)?;
            let mut writer = BufWriter::new(File::create(output)?);
            writer.write_all(&[0;8])?;
            let mut entries = BTreeMap::new();
            for (id, b) in &lib.borgs {
                let offset = writer.stream_position()?;
                rmp_serde::encode::write_named(&mut writer, b)?;
                entries.insert(id, Entry {
                    name:b.name.in_languages(["en"]).unwrap_or(id.as_str()).into(),
                    forms:lib.with_forms(id).into_keys().cloned().collect(),
                    playable:b.health.get(&b.default_colour).is_some_and(|h| !h.is_empty())
                        && b.appearances.contains_key(&b.default_colour),
                    offset, length: 0,
                });
            }
            let directory = writer.stream_position()?;
            rmp_serde::encode::write_named(&mut writer, &format!("{}:{}", VERSION, lib.assets.disc().image.game_id()))?;
            rmp_serde::encode::write_named(&mut writer, &entries)?;
            $(
                rmp_serde::encode::write_named(&mut writer, &lib.$field).context(stringify!($field))?;
            )+
            writer.rewind()?;
            writer.write_all(&directory.to_le_bytes())?;
            writer.flush()?;
            Ok(())
        }

        pub fn load(paths: ContentPaths, cache: &Path) -> Result<(ContentLibrary, Index)> {
            checkpoint!("Opening disc image");
            let image = DiscImage::open(&paths.disc)?;
            checkpoint!("Disc {}: reading battle index",image.game_id());
            let mut file = File::open(cache)?;
            let mut header = [0;8];
            file.read_exact(&mut header)?;
            let directory = u64::from_le_bytes(header);
            file.seek(SeekFrom::Start(directory))?;
            let reader = BufReader::with_capacity(64 * 1024, &file);
            let mut input = rmp_serde::Deserializer::new(reader);
            let version = String::deserialize(&mut input)?;
            ensure!(version == format!("{}:{}", VERSION, image.game_id()),
                "Regenerate battle.cvdata for this disc and build");
            let mut entries = Deserialize::deserialize(&mut input)?;
            measure_entries(&mut entries, directory)?;
            checkpoint!("Loading region profile and archives");
            // Existing Vita installs have only the PAL and Japanese profiles.
            // Keep executable-only updates usable with a matching US cache.
            let profile: RegionProfile = if image.game_id() == "GG4E08" {
                toml::from_str(include_str!("../../../content/regions/gg4e08.toml"))?
            } else {
                RegionProfile::find(&paths.regions(), image.game_id())?
            };
            let bindings: Bindings = toml::from_str(include_str!(concat!(env!("OUT_DIR"), "/campaign.toml")))?;
            let archives = profile.archives(&paths.languages)
                .map(|name| AfsArchive::open(&image, name)).collect::<Result<_, _>>()?;
            let unnamed_archives = vec![UnnamedArchive::open(&image, &profile.audio.archive)?];
            let assets = AssetSource::new(DiscAssets { image, archives, unnamed_archives });
            let campaign = CampaignData::load(&assets, &profile, &bindings.campaign, &bindings.audio)?;
            checkpoint!("Reading battle definitions");
            let mut library = ContentLibrary {
                assets, paths, borgs: Default::default(),
                $($field: Deserialize::deserialize(&mut input).context(stringify!($field))?,)+
                modifications: Default::default(), tables: Default::default(), carried: Default::default(),
                cameras: Default::default(), camera_shots: Default::default(), light_fades: Default::default(),
                glows: Default::default(), portraits: Default::default(), retouches: Default::default(),
                letterings: Default::default(), texts: Default::default(), screens: Default::default(),
                events: campaign.events, commanders: campaign.commanders, palettes: campaign.palettes,
                soundtracks: Default::default(), jingles: campaign.jingles,
                voices: campaign.voices, films: campaign.films, presences: Default::default(),
                services: Default::default(), forms: Default::default(),
            };
            for (name, source) in RECOVERY_ACTIONS {
                if let Some(action) = library.actions.get_mut(&name.parse::<DefinitionId>()?) {
                    restore_knockdown_protection(action, source)?;
                }
            }
            let index = Index {
                entries,
                file: file.into(),
                normal_costs: campaign.normal_costs,
                #[cfg(any(target_os = "vita", feature = "preview"))]
                icons: campaign.icons,
                #[cfg(any(target_os = "vita", feature = "preview"))]
                collection: campaign.collection,
            };
            Ok((library, index.with_forms()))
        }
    };
}

battle_data!(
    picture,
    languages,
    letter_width,
    stray_levels,
    stages,
    affinities,
    actions,
    rules,
    dyes,
    repaints,
    minds,
    behaviours,
    routines,
    effects,
    scripts,
    missions,
    groups,
    free_tables,
    sounds,
    additions,
    obstacles,
    musics
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_sizes_follow_file_order_and_stop_before_the_directory() -> Result<()> {
        let record = |offset| Entry {
            name: String::new(),
            forms: vec![],
            playable: true,
            offset,
            length: 0,
        };
        let a: DefinitionId = "pl0000".parse()?;
        let b: DefinitionId = "pl0100".parse()?;
        let mut entries = BTreeMap::from([(a.clone(), record(80)), (b.clone(), record(8))]);
        measure_entries(&mut entries, 120)?;
        assert_eq!((entries[&a].length, entries[&b].length), (40, 72));
        assert!(measure_entries(&mut entries, 80).is_err());
        entries.insert(a.clone(), record(8));
        assert!(measure_entries(&mut entries, 120).is_err());
        entries.insert(a, record(7));
        assert!(measure_entries(&mut entries, 120).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn bounded_records_match_the_original_stream_reader() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let (_, index) = load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        let mut file = BufReader::new(File::open(cache)?);
        for (id, entry) in &index.entries {
            file.seek(SeekFrom::Start(entry.offset))?;
            let streamed: BorgDefinition = rmp_serde::from_read(&mut file)?;
            assert_eq!(file.stream_position()?, entry.offset + entry.length, "{id}");
            // Compare encodings to include non-finite values and signed zero.
            assert!(
                rmp_serde::to_vec_named(&streamed)? == rmp_serde::to_vec_named(&index.borg(id)?)?,
                "{id}"
            );
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn disc_campaign_extends_v3() -> Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").context("disc")?;
        let cache = std::env::var_os("CAPSULE_CACHE").context("cache")?;
        let (lib, index) = load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        assert_eq!(lib.commanders.len(), 18);
        assert_eq!(lib.voices.len(), 27);
        assert_eq!(lib.films.len(), 2);
        for name in ["opening", "ending"] {
            let film = &lib.films[&name.parse::<DefinitionId>()?];
            lib.assets.open(&film.file)?;
        }
        #[cfg(feature = "preview")]
        for (id, &(tribe, rarity)) in &index.collection {
            if !index.entries.contains_key(id) {
                continue;
            }
            let borg = index.borg(id)?;
            assert_eq!(borg.affinity.as_str(), format!("affinity_{tribe:02}"), "{id}");
            for (colour, rank) in crate::campaign::COLOURS.into_iter().zip(rarity) {
                assert_eq!(borg.rarity.get(colour), Some(&u32::from(rank)), "{id} {colour}");
            }
        }
        #[cfg(feature = "preview")]
        for id in lib
            .commanders
            .values()
            .flat_map(|c| c.squads.iter().flatten())
            .collect::<std::collections::BTreeSet<_>>()
        {
            assert_eq!(
                index.borg(id)?.icon.map(|i| i.piece),
                index.icons.get(id).copied(),
                "{id}"
            );
        }
        assert!(!lib.events.is_empty());
        for commander in lib.commanders.values() {
            for borg in commander.squads.iter().flatten() {
                ensure!(index.entries.contains_key(borg), "Unknown partner borg {borg}");
            }
        }
        Ok(())
    }

    #[test]
    fn only_previous_stock_actions_gain_knockdown_protection() -> Result<()> {
        for (_, source) in RECOVERY_ACTIONS {
            let current: ActionDefinition = toml::from_str(source)?;
            let mut previous = current.clone();
            assert_eq!(previous.enter.0.pop().unwrap().0, "safe_ticks");
            let mut edited = previous.clone();
            edited.stance = "custom".into();
            let original = edited.clone();
            restore_knockdown_protection(&mut edited, source)?;
            assert_eq!(edited, original);
            restore_knockdown_protection(&mut previous, source)?;
            assert_eq!(previous, current);
            restore_knockdown_protection(&mut previous, source)?;
            assert_eq!(previous, current);
        }
        Ok(())
    }
}
