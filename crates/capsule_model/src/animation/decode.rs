use std::collections::BTreeMap;

use capsule_disc::bytes::ByteView;

use super::track_decoder::{animation_length, decode_tracks};
use super::{AnimationClip, AnimationSet, ClipKey, JointTracks};
use crate::DecodeError;
use crate::exchange::ExchangeScene;
use crate::hsd::Archive;
use crate::source::{Decode, SourceFile};

/// A file begins with the place of the list of each group, zero for a group it lacks.
const GROUP_COUNT: u8 = 16;
const WORD: usize = 4;
const GROUP_END: u32 = u32::MAX;

const JOINT_SYMBOL_SUFFIX: &str = "_animjoint";
const JOINT_SYMBOL_SLOT: &str = "_b";

const JOINT_ANIMATION: usize = 0x08;

impl Decode for AnimationSet {
    fn decode(file: &SourceFile<'_>) -> Result<Self, DecodeError> {
        let mut set = match ExchangeScene::read(file)? {
            Some(scene) => scene.animations(),
            None => decode_groups(file.content)?,
        };
        for (position, edit) in file.edits.iter().enumerate() {
            edit.apply_to_clips(&mut set)
                .map_err(|source| DecodeError::Edit { position, source })?;
        }
        Ok(set)
    }
}

/// Decodes the clips of every group of a file of the disc.
fn decode_groups(content: &[u8]) -> Result<AnimationSet, DecodeError> {
    let view = ByteView::new(content);
    let mut clips = BTreeMap::new();
    for group in 0..GROUP_COUNT {
        let list = view.size(usize::from(group) * WORD)?;
        if list == 0 {
            continue;
        }
        for index in 0..=u8::MAX {
            let offset = view.u32(list + usize::from(index) * WORD)?;
            if offset == GROUP_END {
                break;
            }
            if offset != 0 {
                let offset = offset as usize;
                let archive = Archive::parse(view.slice(offset, view.size(offset)?)?)?;
                clips.insert(ClipKey { group, index }, decode_clip(&archive)?);
            }
        }
    }
    Ok(AnimationSet {
        clips,
        names: BTreeMap::new(),
    })
}

/// Number of the joint an entry point moves, as in `pl0000_b07_animjoint`.
fn joint_slot(symbol: &str) -> Option<usize> {
    symbol
        .strip_suffix(JOINT_SYMBOL_SUFFIX)?
        .rsplit_once(JOINT_SYMBOL_SLOT)?
        .1
        .parse()
        .ok()
}

fn decode_clip(archive: &Archive) -> Result<AnimationClip, DecodeError> {
    let mut clip = AnimationClip::default();
    for symbol in archive.symbols() {
        let Some(slot) = joint_slot(&symbol.name) else {
            continue;
        };
        let Some(animation) = archive.pointer(symbol.offset + JOINT_ANIMATION) else {
            continue;
        };
        clip.length = clip.length.max(animation_length(archive, animation)?);
        clip.tracks.insert(
            slot,
            JointTracks::from_channels(decode_tracks(archive, animation)?),
        );
    }
    Ok(clip)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hsd::tests_support::build;

    #[test]
    fn the_last_group_of_a_file_is_read_too() {
        let last = GROUP_COUNT - 1;
        let list = usize::from(GROUP_COUNT) * WORD;
        let archive = list + 3 * WORD;
        let mut file = vec![0; archive];
        file[usize::from(last) * WORD..][..WORD].copy_from_slice(&(list as u32).to_be_bytes());
        file[list + WORD..][..WORD].copy_from_slice(&(archive as u32).to_be_bytes());
        file[list + 2 * WORD..][..WORD].copy_from_slice(&GROUP_END.to_be_bytes());
        file.extend(build(&[], &[], &[]));
        let set = AnimationSet::decode(&SourceFile::alone(&file)).expect("the file is whole");
        let keys: Vec<ClipKey> = set.clips.into_keys().collect();
        assert_eq!(
            keys,
            [ClipKey {
                group: last,
                index: 1
            }]
        );
    }

    #[test]
    fn a_joint_symbol_carries_its_slot() {
        assert_eq!(joint_slot("pl0209_b21_animjoint"), Some(21));
        assert_eq!(joint_slot("scene_data"), None);
    }
}
