use std::cmp::Ordering;

use super::PackedChannel;
use super::pixel::{Rgba, exact_rgb565, rgb565, rgb565_channels};

/// Width and height of a block.
pub(super) const BLOCK_EDGE: usize = 4;
/// Bytes of a block.
pub(super) const BLOCK_SIZE: usize = 8;
/// How many pixels a block has.
pub(super) const BLOCK_PIXELS: usize = BLOCK_EDGE * BLOCK_EDGE;
/// Where the numbers of the pixels start, a row in each byte.
pub(super) const BLOCK_INDICES: usize = 4;
/// Bits of the number of a pixel.
pub(super) const INDEX_BITS: usize = 2;

/// How much of each of the two colours a pixel has.
type Mix = (u16, u16);

/// What the numbers of the pixels mean when the first colour is the greater one, the console mixing eighths and not thirds.
const FOUR_MIXES: [Mix; 4] = [(1, 0), (0, 1), (5, 3), (3, 5)];
/// What they mean otherwise, the last number being for the pixels that nothing shows.
const THREE_MIXES: [Mix; 3] = [(1, 0), (0, 1), HALVES];
/// The mix of the pixels that nothing shows, whose colour still tints the pixels next to them.
const HALVES: Mix = (1, 1);
const NOTHING: usize = THREE_MIXES.len();

/// The two colours of a block, which all of its pixels are made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CompressedBlock {
    pub(super) first: u16,
    pub(super) second: u16,
}

impl CompressedBlock {
    /// All four choices for a complete block. Constant weights keep the
    /// divisions by two and eight cheap on CPUs without integer division.
    pub(super) fn palette(self) -> [Rgba; 4] {
        let (a, b) = (rgb565(self.first), rgb565(self.second));
        let mix = |weights| std::array::from_fn(|i| mixed(a[i], b[i], weights));
        if self.first > self.second {
            [a, b, mix(FOUR_MIXES[2]), mix(FOUR_MIXES[3])]
        } else {
            let half = mix(HALVES);
            [a, b, half, [half[0], half[1], half[2], 0]]
        }
    }

    /// The colour of the pixels that have a number.
    pub(super) fn colour(self, index: usize) -> Rgba {
        let mix = self.mixes().get(index).copied();
        let (first, second) = (rgb565(self.first), rgb565(self.second));
        let [red, green, blue, opaque] =
            std::array::from_fn(|channel| mixed(first[channel], second[channel], mix.unwrap_or(HALVES)));
        [red, green, blue, if mix.is_some() { opaque } else { 0 }]
    }

    /// The block that has exactly some different colours, if there is one.
    pub(super) fn of(colours: &[Rgba]) -> Option<Self> {
        if colours.len() > FOUR_MIXES.len() {
            return None;
        }
        let has_all = |block: &Self| colours.iter().all(|colour| block.index(*colour).is_some());
        // Most of the blocks show their two colours.
        let packed: Vec<_> = colours
            .iter()
            .filter_map(|colour| exact_rgb565(*colour))
            .collect();
        let pairs = packed
            .iter()
            .flat_map(|first| packed.iter().map(|second| (*first, *second)));
        let mut blocks = pairs.map(|(first, second)| Self { first, second });
        let is_whole = colours
            .iter()
            .all(|[_, _, _, alpha]| [0, u8::MAX].contains(alpha));
        blocks.find(has_all).or_else(|| {
            let mut blocks = is_whole.then(|| Self::around(colours)).into_iter().flatten();
            blocks.find(has_all)
        })
    }

    /// The number of the pixels that have a colour.
    pub(super) fn index(self, colour: Rgba) -> Option<usize> {
        (0..=NOTHING).find(|index| self.colour(*index) == colour)
    }

    const fn mixes(self) -> &'static [Mix] {
        if self.first > self.second {
            &FOUR_MIXES
        } else {
            &THREE_MIXES
        }
    }

    /// The blocks whose mixes are some colours, whatever their two colours are.
    fn around(colours: &[Rgba]) -> impl Iterator<Item = Self> {
        let four = choices(colours, &FOUR_MIXES).map(|mixes| (mixes, true));
        let three = choices(colours, &THREE_MIXES).map(|mixes| (mixes, false));
        // Only the blocks of three mixes have pixels that nothing shows.
        let has_holes = colours.iter().any(|colour| is_hole(*colour));
        let four = four.filter(move |_| !has_holes);
        let is_end: Vec<_> = colours
            .iter()
            .map(|colour| exact_rgb565(*colour).is_some())
            .collect();
        let can_be = move |mixes: &[Mix]| {
            let mut mixes = mixes.iter().zip(&is_end);
            mixes.all(|((first, second), is_end)| *is_end || (*first > 0 && *second > 0))
        };
        let all = four.chain(three).filter(move |(mixes, _)| can_be(mixes));
        all.filter_map(|(mixes, is_greater)| {
            let channels = rgb565_channels();
            let mut ends = [[None; ORDERS.len()]; 3];
            for (position, (channel, ends)) in channels.into_iter().zip(&mut ends).enumerate() {
                let values = colours.iter().map(|colour| colour[position]);
                *ends = channel_ends(channel, &mixes.iter().copied().zip(values).collect::<Vec<_>>());
                if ends.iter().all(Option::is_none) {
                    return None;
                }
            }
            Self::joined(&ends, is_greater)
        })
    }

    /// The block whose two colours have some bits in each channel, `is_greater` telling whether the first one is.
    fn joined(ends: &[[Option<[u16; 2]>; ORDERS.len()]; 3], is_greater: bool) -> Option<Self> {
        let orders = || 0..ORDERS.len();
        let all = orders()
            .flat_map(|red| orders().flat_map(move |green| orders().map(move |blue| [red, green, blue])));
        let mut all = all.filter(|orders| {
            let [red, green, blue] = orders.map(|order| ORDERS[order]);
            red.then(green).then(blue).is_gt() == is_greater
        });
        all.find_map(|orders| {
            let bits = |channel: usize| ends[channel][orders[channel]];
            let bits = [bits(0)?, bits(1)?, bits(2)?];
            let whole = |end: usize| bits.iter().fold(0, |all, channel| all | channel[end]);
            Some(Self {
                first: whole(0),
                second: whole(1),
            })
        })
    }
}

/// How a channel of the first colour can be ordered with the one of the second colour.
const ORDERS: [Ordering; 3] = [Ordering::Less, Ordering::Equal, Ordering::Greater];

/// For each order, the bits of a channel in two colours whose mixes have some values.
fn channel_ends(channel: PackedChannel, values: &[(Mix, u8)]) -> [Option<[u16; 2]>; ORDERS.len()] {
    let all: Vec<_> = (0..1_u16 << channel.bits)
        .map(|number| number << channel.lowest_bit)
        .map(|bits| (bits, channel.read(bits.into())))
        .collect();
    let mut ends = [None; ORDERS.len()];
    for (first, second) in all
        .iter()
        .flat_map(|first| all.iter().map(move |second| (first, second)))
    {
        let mut values = values.iter();
        if values.all(|(mix, value)| mixed(first.1, second.1, *mix) == *value) {
            let order = first.0.cmp(&second.0);
            let place = ORDERS.iter().position(|own| *own == order);
            ends[place.unwrap_or_default()].get_or_insert([first.0, second.0]);
        }
    }
    ends
}

/// Whether a pixel of a colour is one that nothing shows.
const fn is_hole([_, _, _, alpha]: Rgba) -> bool {
    alpha == 0
}

/// The ways of giving a different mix to each of some colours, those that nothing shows having the only one they can.
fn choices(colours: &[Rgba], mixes: &'static [Mix]) -> impl Iterator<Item = Vec<Mix>> {
    let holes: Vec<_> = colours.iter().map(|colour| is_hole(*colour)).collect();
    let shown = holes.iter().filter(|is_hole| !**is_hole).count();
    let power = u32::try_from(shown).unwrap_or(u32::MAX);
    let all = 0..mixes.len().checked_pow(power).unwrap_or(0);
    all.filter_map(move |number| {
        let mut left = number;
        let mut chosen = Vec::with_capacity(shown);
        for _ in 0..shown {
            let mix = mixes[left % mixes.len()];
            if chosen.contains(&mix) {
                return None;
            }
            chosen.push(mix);
            left /= mixes.len();
        }
        let mut chosen = chosen.into_iter();
        let all = holes
            .iter()
            .map(|is_hole| if *is_hole { Some(HALVES) } else { chosen.next() });
        all.collect()
    })
}

fn mixed(first: u8, second: u8, (first_share, second_share): Mix) -> u8 {
    let sum = u16::from(first) * first_share + u16::from(second) * second_share;
    (sum / (first_share + second_share)) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_is_found_from_any_of_its_colours() {
        let ends = [0x0000, 0xffff, 0xf800, 0x1234, 0x07c1, 0x8410, 0x8411];
        for (first, second) in ends.iter().flat_map(|first| ends.map(|second| (*first, second))) {
            let block = CompressedBlock { first, second };
            assert_eq!(block.palette(), [0, 1, 2, 3].map(|i| block.colour(i)));
            for shown in 1..1_usize << 4 {
                let indices = (0..4).filter(|index| shown >> index & 1 == 1);
                let colours: Vec<_> = indices.map(|index| block.colour(index)).collect();
                let found = CompressedBlock::of(&colours).expect("a block");
                for colour in colours {
                    let index = found.index(colour).expect("a colour of the block");
                    assert_eq!(found.colour(index), colour);
                }
            }
        }
    }

    #[test]
    fn colours_that_are_not_mixes_have_no_block() {
        let colours = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]];
        assert_eq!(CompressedBlock::of(&colours), None);
        assert_eq!(CompressedBlock::of(&[[255, 0, 0, 128]]), None);
        // Nothing between a red and another colour is black.
        assert_eq!(CompressedBlock::of(&[[255, 0, 0, 255], [0; 4]]), None);
    }

    #[test]
    fn a_pixel_that_nothing_shows_has_the_colour_of_the_others() {
        let block = CompressedBlock {
            first: 0x001f,
            second: 0xf800,
        };
        assert_eq!(block.colour(2), [127, 0, 127, 255]);
        assert_eq!(block.colour(3), [127, 0, 127, 0]);
        let other = CompressedBlock {
            first: block.second,
            second: block.first,
        };
        assert_eq!(other.colour(2), [159, 0, 95, 255]);
        assert_eq!(other.colour(3), [95, 0, 159, 255]);
    }
}
