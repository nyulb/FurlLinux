//! Folders as people have them: the same files in several places. Made-up files alone have nothing in common, and that is where mistakes hide that
//! need two copies which meet: a picture lies in a folder, in its backup, and in the image of a disc, each time with other neighbours.
use crate::{Camera, Content, Drawing, Files, Kind, Packer, Rng, Wrap, any_gif, any_mail};

/// Several files in one, with zeros up to the next multiple of `step`, as in images of discs and in TAR files.
fn in_one<'a>(files: impl Iterator<Item = &'a Vec<u8>>, step: usize, head: usize) -> Vec<u8> {
    let mut out = vec![0; head];
    for data in files {
        out.extend_from_slice(data);
        out.resize(out.len().next_multiple_of(step), 0);
    }
    out
}

/// Adds what lies beside such files: copies of some of them, some with another head, without their end or with a change in the middle, and several in one file.
pub fn with_relatives(mut files: Files, rng: &mut Rng) -> Files {
    let first: Vec<(String, Vec<u8>)> = files.clone().into_iter().collect();
    // most of them, in the order that they had
    let some = |rng: &mut Rng| -> Vec<Vec<u8>> {
        let gone = 2 + rng.below(4);
        first.iter().filter(|_| !rng.one_in(gone)).map(|(_, data)| data.clone()).collect()
    };
    for i in 0..2 + rng.below(3) {
        match rng.below(4) {
            // a copy of the folder
            0 => {
                let gone = 2 + rng.below(4);
                for (name, data) in &first {
                    let (mut data, at) = (data.clone(), rng.below(data.len() + 1));
                    match rng.below(12) {
                        0 => _ = data.splice(at..at, *b"something else"),
                        1 => data.truncate(at),
                        2 => _ = data.splice(..at.min(300), (0..rng.below(900)).map(|i| (i * i >> 3) as u8)),
                        _ if rng.one_in(gone) => continue,
                        _ => {}
                    }
                    files.insert(format!("copy {i}/{name}"), data);
                }
            }
            // the image of a disc, or a backup
            _ => {
                let (step, head) = (*rng.pick(&[2048, 2048, 512, 4096, 1]), *rng.pick(&[0, 512, 32768]));
                let on_it = some(rng);
                files.insert(format!("disc {i}.iso"), in_one(on_it.iter(), step, head));
            }
        }
    }
    files
}

/// A small picture, as they are on web pages and in folders of thumbnails. Some have hardly anything in them.
fn small_picture(rng: &mut Rng) -> Vec<u8> {
    let (width, height) = (80 + rng.below(400), 60 + rng.below(300));
    let most = if rng.one_in(3) { 8 } else { 60 };
    let detail = 1 + rng.below(most);
    Camera { width, height, detail, restart: 0, ..Camera::any(rng) }.shoot(rng)
}

/// A small folder of that kind: pictures for the most part, or files of all kinds, some of them packed.
pub fn a_folder(content: &mut Content) -> Files {
    // mostly photographs, mostly something packed, or anything
    let (photographs, full_of_packed) = match content.rng.below(8) {
        0..5 => (true, false),
        5 | 6 => (false, true),
        _ => (false, false),
    };
    let mut files = Files::new();
    for i in 0..4 + content.rng.below(8) {
        let picture = photographs && !content.rng.one_in(8);
        let packed = if full_of_packed { !content.rng.one_in(4) } else { content.rng.one_in(6) };
        let size = 1 + content.rng.size(150_000);
        let data = if picture {
            small_picture(&mut content.rng)
        } else if packed {
            // everything that is opened and made again
            match content.rng.below(5) {
                0 => any_gif(content, size),
                1 => any_mail(content, size),
                2 => {
                    let drawing = Drawing::any(content, size);
                    let stream = Packer::any(&mut content.rng).pack(&drawing.content, &mut content.rng);
                    drawing.file(&stream, &mut content.rng)
                }
                _ => {
                    let (data, level) = (content.any(size), content.rng.below(9));
                    let stream = Packer::usual(level).pack(&data, &mut content.rng);
                    Wrap::Zip.around(&stream, &data, &mut content.rng)
                }
            }
        } else {
            content.any(size)
        };
        let end = if picture { "jpg" } else { *content.rng.pick(&["txt", "dat", "exe", "zip"]) };
        files.insert(format!("{i:02}.{end}"), data);
    }
    if content.rng.one_in(4) {
        let size = 50_000 + content.rng.below(300_000);
        files.insert("sound.wav".into(), content.make(Kind::Sound, size));
    }
    with_relatives(files, &mut content.rng)
}
