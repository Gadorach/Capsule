use std::collections::{BTreeMap, BTreeSet};

use capsule_disc::bytes::ByteView;
use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

use super::borg_setup::{
    ACTIONS_FIELD, BorgSetup, CUES_FIELD, DESCRIPTORS_FIELD, FAMILY_FIELD, REACTION_DESCRIPTORS_FIELD,
    REACTION_SCRIPTS_FIELD, SCRIPTS_FIELD, STRIKES_FIELD,
};
use super::borg_source::BorgSource;
use super::borg_statistics::BorgStatistics;
use super::chain::ChainReader;
use super::clip_scales::read_clip_scales;
use super::clip_writer::ClipWriter;
use super::collider::{ColliderFile, SwingReader, SwingSource};
use super::descriptor_tables::DescriptorTables;
use super::effect::{PowerPointReader, ShadowReader};
use super::feet_table::read_feet;
use super::fusion_table::{FusionTable, fusion_of};
use super::imported_borgs::ImportedBorgs;
use super::jet::JetReader;
use super::mind::TacticsTable;
use super::name_table::read_name;
use super::offset_table::OffsetTable;
use super::part_table::PartReader;
use super::projectile_reader::ProjectileReader;
use super::script_table::ScriptTable;
use super::shown_borg::ShownBorgTable;
use super::statistics_record::StatisticsRecord;
use super::strike_table::StrikeReader;
use super::trail::TrailReader;
use super::unit_sounds::{CueTable, StrikeSounds, read_borg_sounds};
use super::weapon_table::WeaponTable;
use super::{ActionBinding, BorgBindings, BorgKind, ImportError, OwnBorgBindings, RegionProfile};
use crate::asset::{AssetReference, AssetSource, PictureReference};
use crate::definition::borg::combat::{AimDefinition, AmmunitionDefinition, Resilience};
use crate::definition::borg::{
    AirJump, BodyDefinition, BorgDefinition, BorgSheet, Gauge, MovementDefinition,
};
use crate::definition::common::DefinitionId;

const HALFWORD_SIZE: u32 = 2;
const WORD_SIZE: u32 = 4;
/// Words of flags of each family that tell something of its borgs.
const FLAG_WORDS: u32 = 2;

/// Bits of the tracks a body has, each one with a clip of its own.
const FAMILY_TRACKS: u32 = 0x02;
const FAMILY_JOINT_GROUPS: u32 = 0x0c;
/// Number of places where a joint group ends and the next one starts.
const JOINT_GROUP_LIMITS: u32 = 3;
const FAMILY_MIRRORED_JOINTS: u32 = 0x6c;
const FAMILY_JOINT_ORDER: u32 = 0x8c;
const FAMILY_AIM_JOINT: u32 = 0x10;
const LONGEST_JOINT_ORDER: u32 = 0x20;

/// Group of the scripts of the movements.
const ACTION_ENTRY_SIZE: u32 = 2;

/// Reads the borgs of the disc.
pub(super) struct BorgImporter<'a> {
    pub(super) assets: &'a AssetSource,
    pub(super) executable: &'a DolExecutable,
    pub(super) profile: &'a RegionProfile,
    pub(super) bindings: &'a BorgBindings,
    /// File with the swings every borg can start.
    pub(super) common_colliders: &'a [u8],
    /// The groups of shots the sequences ask the camera for, in the order of their numbers.
    pub(super) camera_shots: &'a [DefinitionId],
}

impl BorgImporter<'_> {
    /// Every borg whose files are on the disc.
    pub(super) fn read(&self) -> Result<ImportedBorgs, ImportError> {
        let mut sources = Vec::new();
        let mut fused = BTreeSet::new();
        for family in 0..self.profile.family_count {
            let count = self
                .executable
                .u8(self.profile.tables.variant_counts.offset(family))?;
            for variant in 0..count {
                let variant = variant.into();
                let source = BorgSource::own(BorgKind { family, variant });
                if self.assets.contains(&source.file()?) {
                    fused.extend(self.fusions().read(source.kind)?.into_values());
                    sources.push(source);
                }
            }
        }
        let mut borgs = ImportedBorgs::default();
        // A borg with files of its own keeps its name, even when another one also turns into it.
        for &source in &sources {
            borgs.names.add(source)?;
        }
        for source in sources {
            // Two borgs that are one have the same files.
            let rider = fused.contains(&source.kind).then(|| source.kind.next());
            self.read_with_forms(source, rider, &mut borgs)?;
        }
        Ok(borgs)
    }

    fn fusions(&self) -> FusionTable<'_> {
        FusionTable {
            executable: self.executable,
            table: self.profile.tables.fusions,
        }
    }

    /// Reads a borg and everything it turns into, which has its files, as has the one that only attacks when it is two.
    fn read_with_forms(
        &self,
        first: BorgSource,
        rider: Option<BorgKind>,
        borgs: &mut ImportedBorgs,
    ) -> Result<(), ImportError> {
        let mut known = BTreeSet::from([first.kind]);
        let mut waiting = vec![first];
        waiting.extend(rider.map(|rider| first.turned_into(rider)));
        while let Some(source) = waiting.pop() {
            let own = self.bindings.own(source.kind);
            let forms = own.forms.values().filter(|form| known.insert(**form));
            waiting.extend(forms.map(|&form| source.turned_into(form)));
            borgs.add(source, self.read_borg(source, own)?)?;
        }
        Ok(())
    }

    fn read_borg(&self, source: BorgSource, own: OwnBorgBindings) -> Result<BorgDefinition, ImportError> {
        let id = &source.id()?;
        let file = source.file()?;
        let BorgKind { family, variant } = source.kind;
        let tables = &self.profile.tables;
        let own_movements = own.movement_sequences.clone();
        let movements = own.movement_group;
        let fusion = fusion_of(&self.fusions().read(source.kind)?, own.fusion)?;
        let setup_function = self
            .setup_function(family, variant)?
            .ok_or_else(|| ImportError::MissingTables { borg: id.clone() })?;
        let setup = BorgSetup::read(self.executable, setup_function, source.kind)?;
        let missing = || ImportError::MissingTables { borg: id.clone() };
        let body = setup.table(FAMILY_FIELD).ok_or_else(missing)?;
        let first_number = setup.statistics().ok_or_else(missing)?;
        let entry = |entry| AssetReference::inside(file.clone(), entry);
        let container = self.assets.open_container(&file)?;
        let statistics_file = container.read(self.bindings.statistics_entry)?;
        let statistics_file = statistics_file.get(first_number..).unwrap_or_default();
        let colliders_file = container.read(self.bindings.colliders_entry)?;
        let short_colliders = |source| ImportError::ShortColliders {
            borg: id.clone(),
            source,
        };
        let short_statistics = |source| ImportError::ShortStatistics {
            borg: id.clone(),
            source,
        };
        let colliders = ColliderFile::new(&colliders_file);
        let foot_sphere = colliders.foot_sphere().map_err(short_colliders)?;
        let statistics = BorgStatistics::read(id, statistics_file, self.executable, body, foot_sphere)?;
        let feet = &self.bindings.feet;
        let parts = PartReader {
            executable: self.executable,
            profile: self.profile,
            bindings: self.bindings,
            borg: id,
            variant,
        }
        .read(&own.parts, family, body)?;
        let chains = ChainReader {
            executable: self.executable,
            tables: &self.profile.layout_tables,
            kinds: &self.bindings.chain_kinds,
        }
        .read(&own.chains)
        .map_err(|source| ImportError::Chain {
            borg: id.clone(),
            source,
        })?;
        let is_animated = container.contains(self.bindings.animations_entry);
        let (launches, sights) = (&own.launches, &own.sights);
        let trail_calls = self.bindings.trails.calls_of(source.kind);
        let mut sequences = BTreeMap::new();
        let table = |field| {
            let address = setup.table(field);
            address
                .map(|address| OffsetTable::open(self.executable, address))
                .transpose()
        };
        let descriptors = if is_animated {
            table(DESCRIPTORS_FIELD)?.zip(table(REACTION_DESCRIPTORS_FIELD)?)
        } else {
            let none = OffsetTable {
                data: ByteView::new(&[]),
                start: 0,
            };
            Some((none, none))
        };
        if let Some((own_descriptors, shared)) = descriptors {
            let descriptors = DescriptorTables {
                own: own_descriptors,
                shared,
                movements,
            };
            let heard_calls = self.bindings.sounds.heard_calls_of(BorgKind { family, variant });
            let writer = ClipWriter {
                parts: &parts,
                common_animations: &self.bindings.common_animations,
                cancels: &self.bindings.cancels,
                camera_shots: self.camera_shots,
                heard_calls: &heard_calls,
                continuations: &own.continuations,
                launches,
                sights,
                trails: &trail_calls,
                borg: BorgKind { family, variant },
                movements: &self.bindings.movements,
            };
            let scales = read_clip_scales(self.executable, body)?;
            let tracks = self.executable.u8(body.offset(FAMILY_TRACKS))?;
            let cues = setup.table(CUES_FIELD);
            let cues = cues
                .map(|cues| CueTable::open(self.executable, cues, tracks))
                .transpose()?;
            let scripts = |field| {
                let scripts = table(field)?;
                Ok::<_, DolExecutableError>(scripts.map(|scripts| ScriptTable {
                    scripts,
                    descriptors,
                    scales,
                    cues,
                }))
            };
            if let Some(table) = scripts(SCRIPTS_FIELD)? {
                let others = &self.bindings.fusion_sequences;
                let others = others.iter().filter(|_| fusion.is_some());
                let others = others.chain(&own_movements);
                for (name, &script) in self.bindings.movement_sequences.iter().chain(others) {
                    let sequence = match table.movement_at(movements.into(), script) {
                        Ok(sequence) => sequence,
                        // A borg without clips waits as its scripts tell it to, and leaves out those that start one.
                        Err(_) if !is_animated => continue,
                        Err(source) => return Err(short_statistics(source)),
                    };
                    sequences.insert(name.clone(), writer.movement_sequence(&sequence));
                }
                if !self.shows_victory(family, variant)? {
                    sequences.remove(&self.bindings.victory_sequence);
                }
                if is_animated {
                    writer
                        .add_sequences(&table, &self.bindings.sequences, &mut sequences)
                        .map_err(short_statistics)?;
                    writer
                        .add_scenes(&table, &own.scenes, &mut sequences)
                        .map_err(short_statistics)?;
                }
            }
            if let Some(table) = scripts(REACTION_SCRIPTS_FIELD)?.filter(|_| is_animated) {
                writer
                    .add_sequences(&table, &self.bindings.reactions, &mut sequences)
                    .map_err(short_statistics)?;
            }
        }
        let projectiles = ProjectileReader {
            executable: self.executable,
            profile: self.profile,
            bindings: self.bindings,
            borg: id,
            variant,
        }
        .read(&own.projectiles)?;
        let strikes = setup.table(STRIKES_FIELD);
        let strikes = strikes.map(|table| self.executable.tail(table)).transpose()?;
        let own_swings = strikes.map(|strikes| SwingSource::of_borg(&colliders_file, strikes));
        let common_strikes = self.executable.tail(tables.common_strikes)?;
        let common_swings = SwingSource::shared(self.common_colliders, common_strikes);
        let reader = SwingReader {
            sources: own_swings.into_iter().chain([common_swings]).collect(),
            strikes: StrikeReader {
                sounds: &StrikeSounds::read(self.executable, self.profile.unit_sounds.hits)?,
                conditions: &self.bindings.conditions,
            },
        };
        let parts = parts
            .into_iter()
            .map(|part| (part.name, part.definition))
            .collect();
        let swings = reader
            .read(&sequences, &projectiles, &parts)
            .map_err(short_colliders)?;
        let actions = setup.table(ACTIONS_FIELD);
        let weapons = WeaponTable {
            executable: self.executable,
            body,
            statistics: statistics_file,
            actions,
        };
        let trail_reader = TrailReader {
            executable: self.executable,
            tables: &self.profile.trails,
            bindings: &self.bindings.trails,
        };
        let trails = trail_calls.iter().map(|call| trail_reader.trails(call));
        let trails = trails.collect::<Result<Vec<_>, _>>()?;
        let shown = trail_reader.shown(source.kind)?;
        let trails = trails.into_iter().flatten().chain(shown).collect();
        let mut weapons = weapons.read(id, &self.bindings.weapons)?;
        for (name, weapon) in &mut weapons {
            // The program itself listens to the buttons that the tables of the disc give no attack to.
            weapon.is_usable |= own.actions.contains_key(name);
        }
        let affinity = self.family_value(tables.affinities, family, variant)?;
        let shown = ShownBorgTable {
            executable: self.executable,
            starts: tables.shown_borgs,
            constants: tables.small_constants,
        };
        let shown = shown.read(source.kind)?;
        let colours = || {
            let colours = self.bindings.colours.iter();
            colours.filter(|colour| container.contains(colour.entry))
        };
        Ok(BorgDefinition {
            name: read_name(self.executable, &self.profile.names, family, variant)?,
            family: format!("family_{family:02x}"),
            icon: self.read_icon(family, variant)?,
            affinity: affinity_id(affinity.into())?,
            energy_cost: self.read_by_colour(tables.energy_costs, family, variant)?,
            rarity: self.read_by_colour(tables.rarities, family, variant)?,
            sheet: BorgSheet {
                size: shown.size.unwrap_or(1.0 / statistics.body.bulk),
                rise: shown.rise,
                ..statistics.sheet
            },
            health: self.read_health(family, variant)?,
            experience: self.read_experience(family, variant)?,
            default_colour: colours()
                .map(|colour| colour.id.clone())
                .next()
                .unwrap_or_default(),
            appearances: colours()
                .map(|colour| (colour.id.clone(), entry(colour.entry)))
                .collect(),
            name_pictures: self
                .bindings
                .name_pictures
                .iter()
                .filter(|(_, position)| container.contains(**position))
                .map(|(name, &position)| (name.clone(), entry(position)))
                .collect(),
            animations: is_animated.then(|| entry(self.bindings.animations_entry)),
            clips: BTreeMap::new(),
            sequences,
            joint_groups: self.read_joint_groups(body)?,
            mirrored_joints: self.read_mirrored_joints(body)?,
            parts,
            chains,
            body_frame: own.body_frame,
            body: BodyDefinition {
                support: own.support,
                trunk_joint: Some(self.bindings.trunk.of(family)),
                ..statistics.body
            },
            feet: feet
                .applies_to(statistics.stance)
                .then(|| read_feet(self.executable, body, feet, family))
                .transpose()?,
            ranges: statistics.ranges,
            aim: AimDefinition {
                tilting_joint: Some(self.bindings.tilting_joint),
                joint: Some(self.executable.u8(body.offset(FAMILY_AIM_JOINT))?.into()),
                turn_rate: statistics.aim_turn_rate,
                strike_turn_rate: statistics.strike_turn_rate,
                waist: Some(self.bindings.waist_joint),
                head: self.bindings.head.look(statistics.build, statistics.head),
                sight: Some(statistics.head[0].seen),
            },
            resilience: Resilience {
                withstands: statistics.withstood.withstood(
                    source.kind,
                    &self.bindings.conditions,
                    &self.bindings.resistances,
                ),
                ..statistics.resilience
            },
            hurt_volumes: colliders.hurt_volumes().map_err(short_colliders)?,
            target_volumes: colliders.target_volumes().map_err(short_colliders)?,
            push_volumes: colliders.push_volumes().map_err(short_colliders)?,
            carry_volumes: colliders.carry_volumes().map_err(short_colliders)?,
            strikes_passengers: self.bindings.open_decks.contains(&family),
            wall_volumes: colliders.wall_volumes().map_err(short_colliders)?,
            strikes: swings.strikes,
            swings: swings.hits,
            shells: swings.shells,
            solids: swings.solids,
            ammunition: self.read_ammunition(family, variant * StatisticsRecord::PER_BORG)?,
            ammunition_levels: self.read_ammunition_levels(family, variant)?,
            weapons,
            projectiles,
            helps_allies: statistics.helps_allies,
            return_distance: self.executable.f32(
                tables
                    .return_distances
                    .offset(statistics.return_distance * WORD_SIZE),
            )?,
            start_height: self
                .bindings
                .start_heights
                .get(&statistics.stance.to_string())
                .copied()
                .unwrap_or_default(),
            returns_at_places: self.bindings.placed_returns.contains(&statistics.stance),
            escapes_minds: own.escapes_minds,
            movement: MovementDefinition {
                air_jump: AirJump {
                    maximum: if self.bindings.endless_air_jumps.contains(&statistics.stance) {
                        u32::MAX
                    } else {
                        statistics.movement.air_jump.maximum
                    },
                    ..statistics.movement.air_jump
                },
                gauge: Gauge {
                    refills_in_air: self.bindings.air_refills.contains(&statistics.stance),
                    ..statistics.movement.gauge
                },
                ..statistics.movement
            },
            camera: statistics.camera,
            role_views: own
                .second_views
                .into_iter()
                .map(|roles| (roles, statistics.second_view))
                .collect(),
            actions: self.read_actions(actions, statistics.stance, own.actions)?,
            attacks: own.attacks,
            plans: own.plans,
            guns: own.guns,
            openings: own.openings,
            tactics: TacticsTable {
                executable: self.executable,
                body,
            }
            .read(&self.bindings.tactics)?,
            forms: forms_of(source, &own.forms)?,
            form_of: source.form_of()?,
            fusion,
            sounds: read_borg_sounds(
                self.executable,
                &self.profile.unit_sounds,
                &self.bindings.sounds,
                source.kind,
                statistics.is_mute,
            )?,
            jets: JetReader {
                executable: self.executable,
                tables: &self.profile.jets,
                bindings: &self.bindings.jets,
            }
            .read(&setup, &own.part_jets)?,
            trails,
            shadows: ShadowReader {
                executable: self.executable,
                lists: tables.shadow_lists,
                borgs: tables.borg_shadows,
                shapes: &self.bindings.shadows,
            }
            .read(source.kind)?,
            power_points: PowerPointReader {
                executable: self.executable,
                lists: tables.power_points,
                families: &self.bindings.power_points,
            }
            .read(source.kind)?,
            guard_effect: own.guard_effect,
            explosion_effect: own.explosion_effect,
            routines: own.routines,
            measured_joints: own.measured_joints,
            extra: own.extra,
        })
    }

    fn family_value(&self, table: Address, family: u32, index: u32) -> Result<u16, DolExecutableError> {
        match self.executable.table_pointer(table, family)? {
            Some(values) => self.executable.u16(values.offset(index * HALFWORD_SIZE)),
            None => Ok(0),
        }
    }

    fn read_icon(&self, family: u32, variant: u32) -> Result<Option<PictureReference>, DolExecutableError> {
        let icons = self.executable.table_pointer(self.profile.tables.icons, family)?;
        icons
            .map(|icons| {
                Ok(PictureReference {
                    scene: self.bindings.icons.clone(),
                    piece: self.executable.u32(icons.offset(variant * WORD_SIZE))? as usize,
                })
            })
            .transpose()
    }

    /// A number for each colour of a borg.
    fn read_by_colour(
        &self,
        table: Address,
        family: u32,
        variant: u32,
    ) -> Result<BTreeMap<String, u32>, DolExecutableError> {
        let colours = &self.bindings.colours;
        let first = variant * colours.len() as u32;
        (first..)
            .zip(colours)
            .map(|(index, colour)| {
                let value = self.family_value(table, family, index)?;
                Ok((colour.id.clone(), value.into()))
            })
            .collect()
    }

    fn read_experience(&self, family: u32, variant: u32) -> Result<Vec<u32>, DolExecutableError> {
        let tables = &self.profile.tables;
        let Some(growths) = self.executable.table_pointer(tables.growths, family)? else {
            return Ok(Vec::new());
        };
        let growth = u32::from(self.executable.u8(growths.offset(variant))?);
        let last_level = self.bindings.levels - 1;
        let first = growth * last_level;
        (first..first + last_level)
            .map(|level| {
                let experience = self
                    .executable
                    .u16(tables.growth_levels.offset(level * HALFWORD_SIZE))?;
                Ok(experience.into())
            })
            .collect()
    }

    fn read_health(
        &self,
        family: u32,
        variant: u32,
    ) -> Result<BTreeMap<String, Vec<u32>>, DolExecutableError> {
        let tables = &self.profile.tables;
        let Some(records) = self.executable.table_pointer(tables.statistics, family)? else {
            return Ok(BTreeMap::new());
        };
        self.read_levels(variant, |record| {
            let health = self.statistics_record(records, record).health()?;
            Ok(health.unsigned_abs().into())
        })
    }

    const fn statistics_record(&self, records: Address, record: u32) -> StatisticsRecord<'_> {
        StatisticsRecord {
            executable: self.executable,
            address: records.offset(record * StatisticsRecord::SIZE),
        }
    }

    /// What a record of the statistics of a borg says, for each level of each colour.
    fn read_levels<T>(
        &self,
        variant: u32,
        read: impl Fn(u32) -> Result<T, DolExecutableError>,
    ) -> Result<BTreeMap<String, Vec<T>>, DolExecutableError> {
        let rows = self.profile.tables.colour_rows;
        (0..)
            .zip(&self.bindings.colours)
            .map(|(colour_index, colour)| {
                let row = u32::from(self.executable.u8(rows.offset(colour_index))?);
                let first = variant * StatisticsRecord::PER_BORG + row;
                let levels = (first..first + self.bindings.levels).map(&read);
                Ok((colour.id.clone(), levels.collect::<Result<_, _>>()?))
            })
            .collect()
    }

    /// The ammunition of a borg at each level of each colour, or nothing when it always has the same.
    fn read_ammunition_levels(
        &self,
        family: u32,
        variant: u32,
    ) -> Result<BTreeMap<String, Vec<BTreeMap<String, AmmunitionDefinition>>>, DolExecutableError> {
        let usual = self.read_ammunition(family, variant * StatisticsRecord::PER_BORG)?;
        let levels = self.read_levels(variant, |record| self.read_ammunition(family, record))?;
        let is_usual = levels.values().flatten().all(|ammunition| *ammunition == usual);
        Ok(if is_usual { BTreeMap::new() } else { levels })
    }

    /// The ammunition a record of the statistics of a family gives.
    fn read_ammunition(
        &self,
        family: u32,
        record: u32,
    ) -> Result<BTreeMap<String, AmmunitionDefinition>, DolExecutableError> {
        let Some(records) = self
            .executable
            .table_pointer(self.profile.tables.statistics, family)?
        else {
            return Ok(BTreeMap::new());
        };
        self.statistics_record(records, record)
            .ammunition(&self.bindings.ammunition)
    }

    /// The joints of each group, which the disc stores as slices of a list.
    fn read_joint_groups(&self, body: Address) -> Result<BTreeMap<String, Vec<usize>>, DolExecutableError> {
        let mut limits = vec![0];
        for limit in 0..JOINT_GROUP_LIMITS {
            limits.push(u32::from(
                self.executable.u8(body.offset(FAMILY_JOINT_GROUPS + limit))?,
            ));
        }
        limits.push(LONGEST_JOINT_ORDER);
        self.bindings
            .joint_groups
            .iter()
            .map(|(name, groups)| {
                let mut joints = Vec::new();
                for &group in groups {
                    let limit = |index: u32| limits.get(index as usize).copied().unwrap_or_default();
                    for place in limit(group)..limit(group + 1).min(LONGEST_JOINT_ORDER) {
                        let joint = self.executable.u8(body.offset(FAMILY_JOINT_ORDER + place))?;
                        joints.push(joint.into());
                    }
                }
                Ok((name.clone(), joints))
            })
            .collect()
    }

    /// The joint on the other side of each joint, in a list the disc fills up with zeros.
    fn read_mirrored_joints(&self, body: Address) -> Result<Vec<usize>, DolExecutableError> {
        let joints = FAMILY_MIRRORED_JOINTS..FAMILY_JOINT_ORDER;
        let mut mirrored = joints
            .map(|place| self.executable.u8(body.offset(place)).map(usize::from))
            .collect::<Result<Vec<_>, _>>()?;
        let last = mirrored.iter().rposition(|joint| *joint != 0);
        mirrored.truncate(last.map_or(0, |last| last + 1));
        Ok(mirrored)
    }

    /// Whether a borg has a pose of its own once it has won.
    fn shows_victory(&self, family: u32, variant: u32) -> Result<bool, DolExecutableError> {
        let word = family * FLAG_WORDS + variant / u32::BITS;
        let flags = self
            .executable
            .u32(self.profile.tables.victories.offset(word * WORD_SIZE))?;
        Ok(flags >> (variant % u32::BITS) & 1 != 0)
    }

    fn read_actions(
        &self,
        table: Option<Address>,
        stance: u8,
        own: BTreeMap<String, DefinitionId>,
    ) -> Result<BTreeMap<String, DefinitionId>, DolExecutableError> {
        let mut actions = self.bindings.common_actions.clone();
        for (role, binding) in &self.bindings.actions {
            if let Some(action) = self.bound_action(table, binding)? {
                actions.insert(role.clone(), action);
            }
        }
        let way = stance.to_string();
        for role in self.bindings.unused_actions.get(&way).into_iter().flatten() {
            actions.remove(role);
        }
        if let Some(others) = self.bindings.movement_actions.get(&way) {
            actions.extend(others.clone());
        }
        actions.extend(own);
        Ok(actions)
    }

    fn bound_action(
        &self,
        table: Option<Address>,
        binding: &ActionBinding,
    ) -> Result<Option<DefinitionId>, DolExecutableError> {
        let bound = match table {
            Some(table) => {
                let number = self
                    .executable
                    .u8(table.offset(binding.slot * ACTION_ENTRY_SIZE + 1))?;
                binding.by_number.get(&number.to_string())
            }
            None => None,
        };
        Ok(bound.or(binding.otherwise.as_ref()).cloned())
    }

    /// The function that prepares a borg.
    fn setup_function(&self, family: u32, variant: u32) -> Result<Option<Address>, DolExecutableError> {
        let setups = self.profile.tables.borg_setups;
        match self.executable.table_pointer(setups, family)? {
            Some(variants) => self.executable.table_pointer(variants, variant),
            None => Ok(None),
        }
    }
}

/// Names of the borgs a borg turns into.
fn forms_of(
    source: BorgSource,
    forms: &BTreeMap<String, BorgKind>,
) -> Result<BTreeMap<String, DefinitionId>, ImportError> {
    let forms = forms.iter();
    forms
        .map(|(name, &form)| Ok((name.clone(), source.turned_into(form).id()?)))
        .collect()
}

/// Name of an affinity, by its number on the disc.
pub(super) fn affinity_id(number: u32) -> Result<DefinitionId, ImportError> {
    Ok(format!("affinity_{number:02}").try_into()?)
}
