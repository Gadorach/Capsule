//! Decodes the films of the discs named by `CAPSULE_TEST_DISCS`, separated like `PATH`.

use capsule_disc::archive::UnnamedArchive;
use capsule_disc::image::DiscImage;
use capsule_film::picture::PictureRate;
use capsule_film::{FilmPart, FilmReader};

const DISCS_VARIABLE: &str = "CAPSULE_TEST_DISCS";
/// Start of the name of the archive the films are in, whose end depends on the region.
const RECORDINGS: &str = "poq_adx";
/// Number of the film of the ending, which is the shortest one.
const ENDING: usize = 2113;
const SIZE: [u32; 2] = [640, 448];

#[test]
fn the_film_of_the_ending_is_whole() {
    let discs = std::env::var_os(DISCS_VARIABLE).unwrap_or_default();
    for disc in std::env::split_paths(&discs).filter(|disc| !disc.as_os_str().is_empty()) {
        let image = DiscImage::open(&disc).expect("a disc");
        let mut files = image.files().iter();
        let archive = files.find(|file| file.name.starts_with(RECORDINGS));
        let name = &archive.expect("the archive of the recordings").name;
        let archive = UnnamedArchive::open(&image, name).expect("an archive");
        let entry = &archive.entries()[ENDING];
        let film = image.read(entry.offset, entry.size).expect("the disc is whole");
        let mut reader = FilmReader::new(film.as_slice());
        let (mut pictures, mut coloured, mut sound) = (0, 0, 0);
        while let Some(part) = reader.next_part().expect("a whole film") {
            match part {
                FilmPart::Sound(bytes) => sound += bytes.len(),
                FilmPart::Picture(picture) => {
                    assert_eq!(picture.size, SIZE);
                    pictures += 1;
                    let (pixels, _) = picture.pixels.as_chunks::<4>();
                    let is_coloured = |[red, _, blue, _]: &[u8; 4]| red.abs_diff(*blue) > 100;
                    coloured += u32::from(pixels.iter().any(is_coloured));
                }
            }
        }
        let rate = PictureRate {
            pictures: 30_000,
            seconds: 1001,
        };
        assert_eq!(reader.rate(), Some(rate));
        assert_eq!((pictures, sound), (1400, 2_491_614));
        assert!(coloured > 0);
    }
}
