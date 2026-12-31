use std::collections::BTreeMap;

use serde::Deserialize;

use super::{ActionBinding, BeamBindings, ColourBinding, LobbedBindings, ObjectBindings, ThrownBindings};
use crate::asset::AssetReference;
use crate::definition::common::DefinitionId;
use crate::import::chain::ChainKind;
use crate::import::effect::FamilyLists;
use crate::import::jet::JetBindings;
use crate::import::layout::RecordLayout;
use crate::import::movement_call::MovementCall;
use crate::import::own_borg_bindings::OwnBorgBindings;
use crate::import::trail::TrailBindings;
use crate::import::unit_sounds::BorgSoundBindings;
use crate::import::{BorgKind, ConditionBinding, FeetBinding, HeadBinding, ResistanceBinding, TrunkBinding};

/// How the disc becomes borgs.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BorgBindings {
    /// Position of the statistics in the container of a borg.
    pub statistics_entry: usize,
    /// Position of the shapes of the body in the container of a borg.
    pub colliders_entry: usize,
    /// Position of the animations in the container of a borg.
    pub animations_entry: usize,
    /// Positions of the pictures of the name in the container of a borg, by what they are for.
    pub name_pictures: BTreeMap<String, usize>,
    /// Animation file every borg can play.
    pub common_animations: AssetReference,
    /// File with the swings every borg can start.
    pub common_colliders: AssetReference,
    /// Scene with the icons of the borgs.
    pub icons: AssetReference,
    /// Number of levels.
    pub levels: u32,
    /// Joint that tilts the whole body.
    pub tilting_joint: usize,
    /// Joint that holds the left hand.
    pub left_hand_joint: usize,
    /// Joint that holds the right hand.
    pub right_hand_joint: usize,
    /// Joint that turns the upper body.
    pub waist_joint: usize,
    /// Height above the floor the borgs come at, by the number of the way they move.
    pub start_heights: BTreeMap<String, f32>,
    /// Numbers of the ways to move of the borgs that only come back at the places the stage has for them.
    pub placed_returns: Vec<u8>,
    /// Which borgs stand on their feet.
    pub feet: FeetBinding,
    /// Which borgs turn their head to their target.
    pub head: HeadBinding,
    /// Which joint holds their trunk.
    pub trunk: TrunkBinding,
    /// Families of the borgs whose allies on board can strike them, and be struck by them.
    pub open_decks: Vec<u32>,
    /// Numbers of the ways to move whose gauge also fills again in the air.
    pub air_refills: Vec<u8>,
    /// Numbers of the ways to move that can jump in the air without end.
    pub endless_air_jumps: Vec<u8>,
    /// Actions of the borgs that move in another way than the others, by role, by the number of this way.
    pub movement_actions: BTreeMap<String, BTreeMap<String, DefinitionId>>,
    /// Roles of the actions these borgs never start although the disc has them, by the same number.
    pub unused_actions: BTreeMap<String, Vec<String>>,
    /// Colours in the order of the tables.
    pub colours: Vec<ColourBinding>,
    /// Sequence that only the borgs that show that they have won keep.
    pub victory_sequence: String,
    /// Script of the movements each sequence comes from.
    pub movement_sequences: BTreeMap<String, usize>,
    /// The same for the borgs that become one with another one.
    pub fusion_sequences: BTreeMap<String, usize>,
    /// Group of scripts each kind of sequence comes from.
    pub sequences: BTreeMap<String, usize>,
    /// Group of scripts each kind of reaction comes from.
    pub reactions: BTreeMap<String, usize>,
    /// Groups of joints of the disc that make each group that can play a sequence of its own.
    pub joint_groups: BTreeMap<String, Vec<u32>>,
    /// Place of each ammunition in the records of a borg.
    pub ammunition: BTreeMap<String, u32>,
    /// Slot of each weapon in the tables of a borg.
    pub weapons: BTreeMap<String, u32>,
    /// What can cut an attack short, in the order of the bits of the disc.
    pub cancels: Vec<String>,
    /// Slot of each attack the machine chooses from.
    pub tactics: BTreeMap<String, u32>,
    /// What the flags of the strikes give to what they hit, the last ones winning.
    pub conditions: Vec<ConditionBinding>,
    /// What else the borgs can withstand.
    pub resistances: Vec<ResistanceBinding>,
    /// What the thrown weapons have in common.
    pub thrown: ThrownBindings,
    /// What the beams have in common.
    pub beams: BeamBindings,
    /// What the objects that borgs shoot have in common.
    pub objects: ObjectBindings,
    /// What the lobbed objects have in common.
    pub lobbed: LobbedBindings,
    /// What the jets of the bodies have in common.
    pub jets: JetBindings,
    /// What the trails of the weapons have in common, and what starts them.
    pub trails: TrailBindings,
    /// What the scripts of the borgs ask for when a clip starts moving the unit, or stops.
    pub movements: Vec<MovementCall>,
    /// Names of the shapes of the shadows, by kind, then by outline.
    pub shadows: Vec<Vec<String>>,
    /// Lists of the points where a power shows, for the families that have one for each borg.
    pub power_points: Vec<FamilyLists>,
    /// How the other tables of projectiles are read, by name.
    #[serde(default)]
    pub projectile_layouts: BTreeMap<String, RecordLayout>,
    /// How the tables of the parts of the borgs are read, by name.
    #[serde(default)]
    pub part_layouts: BTreeMap<String, RecordLayout>,
    /// How the joints of the borgs that hang swing, by the name of their kind.
    #[serde(default)]
    pub chain_kinds: BTreeMap<String, ChainKind>,
    /// Actions every borg has, by role.
    pub common_actions: BTreeMap<String, DefinitionId>,
    /// Actions that depend on the borg, by role.
    pub actions: BTreeMap<String, ActionBinding>,
    /// What the borgs are heard doing.
    pub sounds: BorgSoundBindings,
    /// What each borg has of its own, from the file named after it.
    #[serde(skip)]
    pub own: BTreeMap<BorgKind, OwnBorgBindings>,
}

impl BorgBindings {
    /// What a borg has of its own.
    #[must_use]
    pub fn own(&self, borg: BorgKind) -> OwnBorgBindings {
        self.own.get(&borg).cloned().unwrap_or_default()
    }
}
