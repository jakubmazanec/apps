//! The project and settings files (S2, S3): chunks of fixed fields and (ID, value) pairs.

use super::pool::{Engine, SOUND_DEFAULTS, Sample, Sound, SoundNumber};
use super::settings::DeviceSettings;
use super::track::Effect;
use super::{Pattern, PatternList, Project, Signature};
use crate::budget;
use crate::control::bars::LENGTHS;
use crate::format::{
    Bad, HEADER, Reader, Tag, Writer, put_chunk, put_file, read_chunks, write_header,
};
use crate::keys::CHORD_NOTES;
use crate::label::Label;
use crate::library::Library;
use crate::param::{Curve, ENTRIES, Entry, KEY, OWN_SHAPE, ParamId, QUANTIZE, SCALE, Scope, TEMPO};
use crate::storage::Path;
use crate::store::Tree;

/// The bytes of a listed pattern in `PATS`.
const PATTERN: usize = 9;

/// The entries of `scope`, in list order.
fn entries(scope: Scope) -> impl Iterator<Item = &'static Entry> {
    ENTRIES.iter().filter(move |entry| entry.scope == scope)
}

/// The bytes of a pair for each entry of `scope`.
fn pairs_size(scope: Scope) -> usize {
    entries(scope).count() * 8
}

/// Writes a pair, the ID and `value` of it, for each entry of `scope`.
fn put_pairs(fields: &mut Writer, scope: Scope, value: impl Fn(ParamId) -> i32) {
    for entry in entries(scope) {
        fields.put(&u32::from(entry.id.0).to_le_bytes());
        fields.put(&value(entry.id).to_le_bytes());
    }
}

/// Gives `set` each pair of `pairs` whose ID is an entry of `scope`, its value stopped at the
/// entry's lowest or highest. Another ID is skipped, and an entry without a pair keeps its value.
/// A list's value that is none of its keys is damaged.
fn take_pairs(pairs: &[u8], scope: Scope, mut set: impl FnMut(ParamId, i32)) -> Result<(), Bad> {
    let mut pairs = Reader(pairs);
    while let (Ok(id), Ok(value)) = (pairs.u32(), pairs.u32()) {
        if let Some(entry) = entries(scope).find(|entry| u32::from(entry.id.0) == id) {
            if entry.curve == Curve::List
                && !entry
                    .choices
                    .iter()
                    .any(|choice| i32::from(choice.key) == value as i32)
            {
                return Err(Bad::Damaged);
            }
            set(entry.id, (value as i32).clamp(entry.low, entry.high));
        }
    }
    Ok(())
}

/// Writes the project file into `out` from chunk `from` (0 starts with the header): as many whole
/// chunks as fit. Gives the next chunk to write, none once the file is whole, and the bytes.
pub fn write_project(
    project: &Project,
    number: u32,
    library: &Library,
    from: u32,
    out: &mut [u8],
) -> (Option<u32>, usize) {
    let sounds = project.pool.sounds();
    let (tracks, slots) = (project.tracks.len(), project.tracks[0].slots.len());
    let (sound_end, track_end) = (1 + sounds.len(), 1 + sounds.len() + tracks);
    let slot_end = track_end + tracks * slots;
    let total = slot_end as u32 + 1;
    let mut written = 0;
    if from == 0 {
        write_header(out, total);
        written = HEADER;
    }
    for chunk in from..total {
        let rest = &mut out[written..];
        let size = match chunk as usize {
            0 => put_chunk(
                rest,
                *b"PROJ",
                4 + 4 + 2 + 1 + 1 + pairs_size(Scope::Project),
                |content| {
                    let mut fields = Writer(content);
                    fields.put(&number.to_le_bytes());
                    fields.put(&project.pool.next().to_le_bytes());
                    fields.put(&project.next_number.to_le_bytes());
                    fields.put(&[project.signature.beats, project.signature.unit]);
                    put_pairs(&mut fields, Scope::Project, |id| {
                        if id == TEMPO.id {
                            // At most 30,000, so it fits.
                            project.tempo as i32
                        } else if id == QUANTIZE.id {
                            i32::from(project.quantize)
                        } else if id == KEY.id {
                            i32::from(project.key)
                        } else if id == SCALE.id {
                            i32::from(project.scale)
                        } else {
                            project.master
                        }
                    });
                },
            ),
            at if at < sound_end => {
                let sound = &sounds[at - 1];
                let path = match sound.engine {
                    Engine::Synth => Path::new(),
                    Engine::Sample(Sample::File(file)) => library.path(file),
                    Engine::Sample(Sample::Missing(path)) => path,
                };
                put_chunk(
                    rest,
                    *b"SOUN",
                    4 + 1
                        + 1
                        + sound.name.as_str().len()
                        + 1
                        + path.as_str().len()
                        + pairs_size(Scope::Sound),
                    |content| {
                        let mut fields = Writer(content);
                        fields.put(&sound.number.0.to_le_bytes());
                        fields.put(&[u8::from(matches!(sound.engine, Engine::Sample(_)))]);
                        fields.text(sound.name.as_str());
                        fields.text(path.as_str());
                        put_pairs(&mut fields, Scope::Sound, |id| sound.value(id));
                    },
                )
            }
            at if at < track_end => {
                let track = &project.tracks[at - sound_end];
                put_chunk(
                    rest,
                    *b"TRAK",
                    1 + track.pads.len() * 4 + pairs_size(Scope::Track),
                    |content| {
                        let mut fields = Writer(content);
                        fields.put(&[(at - sound_end) as u8]);
                        for pad in track.pads {
                            fields.put(&pad.map_or(0, |sound| sound.0).to_le_bytes());
                        }
                        put_pairs(&mut fields, Scope::Track, |id| track.value(id));
                    },
                )
            }
            at if at < slot_end => {
                let (track, slot) = ((at - track_end) / slots, (at - track_end) % slots);
                let slot_of = &project.tracks[track].slots[slot];
                put_chunk(
                    rest,
                    *b"SLOT",
                    1 + 1 + 2 + pairs_size(Scope::Slot),
                    |content| {
                        let mut fields = Writer(content);
                        fields.put(&[track as u8, slot as u8]);
                        fields.put(&slot_of.effect.key().to_le_bytes());
                        put_pairs(&mut fields, Scope::Slot, |id| slot_of.value(id));
                    },
                )
            }
            _ => put_chunk(
                rest,
                *b"PATS",
                usize::from(project.list.len()) * PATTERN,
                |content| {
                    let mut fields = Writer(content);
                    for slot in project.list.slots() {
                        let pattern = &project.patterns[usize::from(slot)];
                        fields.put(&pattern.number.to_le_bytes());
                        fields.put(&pattern.bars.to_le_bytes());
                        fields.put(&[u8::from(pattern.changed)]);
                        fields.put(&pattern.notes.to_le_bytes());
                    }
                },
            ),
        };
        let Some(size) = size else {
            return (Some(chunk), written);
        };
        written += size;
    }
    (None, written)
}

/// Reads one chunk into `project`, which began as `Project::new()`. A sample sound comes back
/// MISSING by its path; the opening links it (S14). The patterns come back in slots from 0, in
/// list order, with no notes.
pub fn read_project(project: &mut Project, tag: Tag, content: &[u8]) -> Result<(), Bad> {
    let mut content = Reader(content);
    match &tag {
        b"PROJ" => {
            // The number is not read back: the project's folder names it.
            content.u32()?;
            project.pool.set_next(content.u32()?);
            project.next_number = content.u16()?;
            project.signature = Signature {
                beats: content.u8()?,
                unit: content.u8()?,
            };
            // The SIGNATURE picker's: 1 to 16 beats of a quarter or an eighth.
            if !(1..=16).contains(&project.signature.beats)
                || !matches!(project.signature.unit, 4 | 8)
            {
                return Err(Bad::Damaged);
            }
            take_pairs(content.0, Scope::Project, |id, value| {
                if id == TEMPO.id {
                    project.tempo = value as u32;
                } else if id == QUANTIZE.id {
                    project.quantize = value != 0;
                } else if id == KEY.id {
                    // A list's value is one of its keys, 0 to 11, so it fits.
                    project.key = value as u8;
                } else if id == SCALE.id {
                    project.scale = value as u8;
                } else {
                    project.master = value;
                }
            })?;
        }
        b"SOUN" => {
            if project.pool.sounds().len() == budget::POOL_SOUNDS {
                return Err(Bad::Damaged);
            }
            let number = SoundNumber(content.u32()?);
            // The pool finds a sound by its number, so the numbers ascend from 1.
            // A new sound takes the next number, which PROJ gave already, so each is below it.
            if project.pool.sounds().last().map_or(0, |last| last.number.0) >= number.0
                || number.0 >= project.pool.next()
            {
                return Err(Bad::Damaged);
            }
            let is_sample = content.u8()?;
            let mut name = Label::new();
            name.push_str(content.text()?);
            let mut path = Path::new();
            path.push_str(content.text()?);
            let engine = match is_sample {
                0 => Engine::Synth,
                1 => Engine::Sample(Sample::Missing(path)),
                _ => return Err(Bad::Damaged),
            };
            let mut values = SOUND_DEFAULTS;
            take_pairs(content.0, Scope::Sound, |id, value| {
                values[Sound::place(id)] = value;
            })?;
            project.pool.restore(number, name, engine, values);
        }
        b"TRAK" => {
            let track = project
                .tracks
                .get_mut(usize::from(content.u8()?))
                .ok_or(Bad::Damaged)?;
            for pad in 0..12 {
                let sound = Some(SoundNumber(content.u32()?)).filter(|sound| sound.0 != 0);
                if sound.is_some_and(|sound| project.pool.get(sound).is_none()) {
                    return Err(Bad::Damaged);
                }
                track.put(pad, sound);
            }
            take_pairs(content.0, Scope::Track, |id, value| track.set(id, value))?;
            // A shape's lowest note is bit 0, and a chord holds at most `CHORD_NOTES` notes.
            let shape = track.value(OWN_SHAPE.id);
            if shape & 1 == 0 || shape.count_ones() as usize > CHORD_NOTES {
                return Err(Bad::Damaged);
            }
        }
        b"SLOT" => {
            let track = project
                .tracks
                .get_mut(usize::from(content.u8()?))
                .ok_or(Bad::Damaged)?;
            let slot = track
                .slots
                .get_mut(usize::from(content.u8()?))
                .ok_or(Bad::Damaged)?;
            let key = content.u16()?;
            slot.effect = Effect::ALL
                .into_iter()
                .find(|effect| effect.key() == key)
                .ok_or(Bad::Damaged)?;
            take_pairs(content.0, Scope::Slot, |id, value| slot.set(id, value))?;
        }
        b"PATS" => {
            let listed = content.0.len() / PATTERN;
            if !(16..=budget::PATTERNS).contains(&listed) {
                return Err(Bad::Damaged);
            }
            project.list = PatternList::first(listed as u16);
            for pattern in &mut project.patterns[..listed] {
                *pattern = Pattern {
                    number: content.u16()?,
                    bars: content.u16()?,
                    changed: content.u8()? != 0,
                    notes: content.u32()?,
                    tracks: [Tree(None); 4],
                };
                if !LENGTHS.contains(&pattern.bars) {
                    return Err(Bad::Damaged);
                }
            }
        }
        _ => {}
    }
    Ok(())
}

pub fn write_settings(settings: &DeviceSettings, out: &mut [u8]) -> usize {
    put_file(
        out,
        *b"SETS",
        pairs_size(Scope::Device) + 4 + 4,
        |content| {
            let mut fields = Writer(content);
            put_pairs(&mut fields, Scope::Device, |id| settings.get(id));
            fields.put(&settings.last_project.to_le_bytes());
            fields.put(&settings.next_project.to_le_bytes());
        },
    )
}

pub fn read_settings(file: &[u8]) -> Result<DeviceSettings, Bad> {
    let mut settings = DeviceSettings::new();
    read_chunks(file, |tag, content| {
        if &tag == b"SETS" {
            let (pairs, projects) =
                content.split_at(content.len().checked_sub(8).ok_or(Bad::Damaged)?);
            take_pairs(pairs, Scope::Device, |id, value| settings.set(id, value))?;
            let mut projects = Reader(projects);
            settings.last_project = projects.u32()?;
            settings.next_project = projects.u32()?;
        }
        Ok(())
    })?;
    Ok(settings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::{dump, read_header, take_chunk};
    use crate::library::FileId;
    use crate::param::{
        ARP_MODE, CHORD, CUTOFF, DELAY_TIME, GRID, LEVEL, MUTE, OWN_SHAPE, RANGE, REPEAT,
        REPEAT_LENGTH, REVERB_LEVEL, SWING, TRACK_LEVEL, VELOCITY,
    };
    use crate::project::track::Slot;
    use std::boxed::Box;
    use std::vec::Vec;

    /// A new project to copy into a `Box`: a debug build of a call of `Project::new` needs more
    /// stack than the test thread leaves room for.
    #[expect(
        clippy::large_const_arrays,
        reason = "a constant is copied straight to the heap, a call is built on the stack first"
    )]
    const NEW: Project = Project::new();
    /// The same for a library.
    #[expect(
        clippy::large_const_arrays,
        reason = "a constant is copied straight to the heap, a call is built on the stack first"
    )]
    const NEW_LIBRARY: Library = Library::new();

    static FACTORY: Project = Project::factory();
    static NO_FILES: Library = Library::new();

    /// The file of `project` as `write_project` gives it in pages of `page` bytes, each page's
    /// bytes in turn.
    fn pages(project: &Project, library: &Library, page: usize) -> Vec<Vec<u8>> {
        let mut pages = Vec::new();
        let mut from = Some(0);
        while let Some(chunk) = from {
            let mut out = std::vec![0; page];
            let (next, written) = write_project(project, 1, library, chunk, &mut out);
            assert!(
                written > 0,
                "a page of {page} bytes holds no chunk from {chunk}"
            );
            out.truncate(written);
            pages.push(out);
            from = next;
        }
        pages
    }

    /// A new project that every chunk of the pages is read into.
    fn read_pages(pages: &[Vec<u8>]) -> Box<Project> {
        let mut project = Box::new(NEW);
        read_chunks(&pages.concat(), |tag, content| {
            read_project(&mut project, tag, content)
        })
        .unwrap();
        project
    }

    /// How many chunks `bytes` holds, which must end with the last of them.
    fn whole_chunks(mut bytes: &[u8]) -> u32 {
        let mut chunks = 0;
        while !bytes.is_empty() {
            let (_, _, size) = take_chunk(bytes).unwrap().unwrap();
            bytes = &bytes[size..];
            chunks += 1;
        }
        chunks
    }

    #[test]
    fn the_factory_project_comes_back_whole() {
        let pages = pages(&FACTORY, &NO_FILES, 512);

        assert!(pages.len() > 13);
        assert_eq!(*read_pages(&pages), FACTORY);
    }

    #[test]
    fn a_project_with_every_saved_field_changed_comes_back_whole() {
        let mut project = Box::new(NEW);
        let sound = project.pool.new_synth().unwrap();
        project.pool.get_mut(sound).unwrap().set(CUTOFF.id, 1_234);
        project.pool.new_synth().unwrap();
        project.pool.delete(SoundNumber(2));
        project.pool.set_next(50);
        project.put(3, Some(sound));
        project.tracks[2].set(TRACK_LEVEL.id, 1_000);
        project.tracks[3].set(MUTE.id, 1);
        project.tracks[1].set(GRID.id, 640);
        project.tracks[1].set(SWING.id, 70);
        project.tracks[2].set(CHORD.id, 1);
        project.tracks[2].set(OWN_SHAPE.id, 137);
        project.tracks[1].set(REPEAT.id, 1);
        project.tracks[1].set(ARP_MODE.id, 4);
        project.tracks[1].set(RANGE.id, 3);
        project.tracks[1].set(REPEAT_LENGTH.id, 25);
        project.tracks[1].slots[4] = Slot::new(Effect::Reverb);
        project.tracks[1].slots[4].set(REVERB_LEVEL.id, 777);
        project.tracks[0].slots[0].set(DELAY_TIME.id, 1_920);
        project.tempo = 9_050;
        project.master = 1_234;
        project.quantize = false;
        project.key = 9;
        project.scale = 2;
        project.signature = Signature { beats: 7, unit: 8 };
        project.next_number = 40;
        project.list.push(16);
        project.patterns[16] = Pattern {
            bars: 16,
            tracks: project.patterns[16].tracks,
            changed: true,
            number: 33,
            notes: 12,
        };

        assert_eq!(*read_pages(&pages(&project, &NO_FILES, 512)), *project);
    }

    #[test]
    fn the_patterns_come_back_in_list_order_from_slot_0() {
        let mut project = Box::new(NEW);
        project.list.remove(2);
        project.list.push(30);
        project.patterns[30].number = 99;

        let read = read_pages(&pages(&project, &NO_FILES, 512));

        assert!(read.list.slots().eq(0..16));
        assert!(
            read.list
                .slots()
                .map(|slot| read.patterns[usize::from(slot)].number)
                .eq((1..17).filter(|&number| number != 3).chain([99]))
        );
    }

    #[test]
    fn a_project_of_1024_sounds_spans_pages() {
        let mut project = Box::new(NEW);
        while project.pool.new_synth().is_ok() {}
        assert_eq!(project.pool.sounds().len(), 1_024);

        let pages = pages(&project, &NO_FILES, 4_096);

        assert!(pages.len() > 50);
        assert_eq!(read_header(&pages[0]), Ok(1_024 + 30));
        let chunks: u32 = pages
            .iter()
            .enumerate()
            .map(|(page, bytes)| whole_chunks(&bytes[if page == 0 { HEADER } else { 0 }..]))
            .sum();
        assert_eq!(chunks, 1_024 + 30);
        assert_eq!(read_pages(&pages).pool, project.pool);
    }

    #[test]
    fn a_sample_sound_saves_its_path() {
        let mut library = Box::new(NEW_LIBRARY);
        library.add(FileId(0), "drums/Kick.wav").unwrap();
        let mut project = Box::new(NEW);
        let kick = project
            .pool
            .new_sample(FileId(0), library.file(FileId(0)))
            .unwrap();
        let gone = project.pool.new_synth().unwrap();
        project.pool.get_mut(gone).unwrap().engine =
            Engine::Sample(Sample::Missing(Path::of("samples/gone/Snare.wav")));

        let read = read_pages(&pages(&project, &library, 512));

        assert_eq!(
            read.pool.get(kick).unwrap().engine,
            Engine::Sample(Sample::Missing(Path::of("samples/drums/Kick.wav")))
        );
        assert_eq!(
            read.pool.get(gone).unwrap().engine,
            Engine::Sample(Sample::Missing(Path::of("samples/gone/Snare.wav")))
        );
        assert_eq!(read.pool.get(kick).unwrap().name.as_str(), "Kick");
    }

    /// A synth sound's chunk written by hand: number 7, "Odd" and these (ID, value) pairs.
    fn odd_sound(out: &mut [u8], pairs: &[(u16, i32)]) {
        put_chunk(out, *b"SOUN", 4 + 1 + 4 + 1 + pairs.len() * 8, |content| {
            let mut sound = Writer(content);
            sound.put(&7u32.to_le_bytes());
            sound.put(&[0]);
            sound.text("Odd");
            sound.text("");
            for &(id, value) in pairs {
                sound.put(&u32::from(id).to_le_bytes());
                sound.put(&value.to_le_bytes());
            }
        })
        .unwrap();
    }

    #[test]
    fn an_unknown_id_is_skipped_and_a_missing_one_defaults() {
        let mut chunk = [0; 128];
        odd_sound(
            &mut chunk,
            &[(CUTOFF.id.0, 12_345), (65_000, 5), (LEVEL.id.0, i32::MAX)],
        );
        let (tag, content, _) = take_chunk(&chunk).unwrap().unwrap();
        let mut project = Box::new(NEW);
        // As PROJ, read first, gives it.
        project.pool.set_next(8);

        read_project(&mut project, tag, content).unwrap();

        let sound = project.pool.get(SoundNumber(7)).unwrap();
        let mut expected = SOUND_DEFAULTS;
        expected[Sound::place(CUTOFF.id)] = 12_345;
        expected[Sound::place(LEVEL.id)] = LEVEL.high;
        assert_eq!((sound.name.as_str(), sound.engine), ("Odd", Engine::Synth));
        assert_eq!(sound.values, expected);
    }

    #[test]
    fn a_track_saved_before_grids_opens_at_1_16() {
        let mut chunk = [0; 128];
        put_chunk(&mut chunk, *b"TRAK", 1 + 12 * 4 + 2 * 8, |content| {
            let mut track = Writer(content);
            track.put(&[2]);
            track.put(&[0; 12 * 4]);
            for (id, value) in [(TRACK_LEVEL.id.0, 1_000i32), (MUTE.id.0, 1)] {
                track.put(&u32::from(id).to_le_bytes());
                track.put(&value.to_le_bytes());
            }
        })
        .unwrap();
        let (tag, content, _) = take_chunk(&chunk).unwrap().unwrap();
        let mut project = Box::new(NEW);

        assert_eq!(read_project(&mut project, tag, content), Ok(()));

        assert_eq!(project.tracks[2].value(TRACK_LEVEL.id), 1_000);
        assert_eq!(project.tracks[2].value(MUTE.id), 1);
        assert_eq!(project.tracks[2].value(GRID.id), 480);
        assert_eq!(project.tracks[2].value(SWING.id), 50);
        assert_eq!(project.tracks[2].value(CHORD.id), 0);
        assert_eq!(project.tracks[2].value(OWN_SHAPE.id), 145);
        assert_eq!(project.tracks[2].value(REPEAT.id), 0);
        assert_eq!(project.tracks[2].value(ARP_MODE.id), 0);
        assert_eq!(project.tracks[2].value(RANGE.id), 1);
        assert_eq!(project.tracks[2].value(REPEAT_LENGTH.id), 50);
    }

    #[test]
    fn a_project_saved_before_scales_opens_in_c_chromatic() {
        let mut chunk = [0; 128];
        put_chunk(&mut chunk, *b"PROJ", 4 + 4 + 2 + 1 + 1 + 8, |content| {
            let mut fields = Writer(content);
            fields.put(&1u32.to_le_bytes());
            fields.put(&1u32.to_le_bytes());
            fields.put(&17u16.to_le_bytes());
            fields.put(&[4, 4]);
            fields.put(&u32::from(TEMPO.id.0).to_le_bytes());
            fields.put(&9_000i32.to_le_bytes());
        })
        .unwrap();
        let (tag, content, _) = take_chunk(&chunk).unwrap().unwrap();
        let mut project = Box::new(NEW);

        assert_eq!(read_project(&mut project, tag, content), Ok(()));

        assert_eq!(project.tempo, 9_000);
        assert_eq!((project.key, project.scale), (0, 0));
    }

    #[test]
    fn a_shape_without_its_lowest_note_or_with_13_notes_is_damaged() {
        let read_shape = |shape: i32| {
            let mut chunk = [0; 128];
            put_chunk(&mut chunk, *b"TRAK", 1 + 12 * 4 + 8, |content| {
                let mut track = Writer(content);
                track.put(&[0]);
                track.put(&[0; 12 * 4]);
                track.put(&u32::from(OWN_SHAPE.id.0).to_le_bytes());
                track.put(&shape.to_le_bytes());
            })
            .unwrap();
            let (tag, content, _) = take_chunk(&chunk).unwrap().unwrap();
            let mut project = Box::new(NEW);
            let read = read_project(&mut project, tag, content);
            (read, project.tracks[0].value(OWN_SHAPE.id))
        };

        assert_eq!(read_shape(136).0, Err(Bad::Damaged));
        assert_eq!(read_shape(8_191).0, Err(Bad::Damaged));
        assert_eq!(read_shape(4_095), (Ok(()), 4_095));
    }

    #[test]
    fn an_unknown_tag_is_skipped() {
        let mut project = Box::new(NEW);

        assert_eq!(read_project(&mut project, *b"XXXX", &[1, 2, 3]), Ok(()));

        assert_eq!(*project, NEW);
    }

    #[test]
    fn a_chunk_the_project_cannot_hold_is_damaged() {
        let mut project = Box::new(NEW);
        // Too short, or a track that does not exist.
        for tag in [*b"PROJ", *b"SOUN", *b"TRAK", *b"SLOT"] {
            assert_eq!(read_project(&mut project, tag, &[9]), Err(Bad::Damaged));
        }
        assert_eq!(
            read_project(&mut project, *b"PATS", &[0; 9 * 1_000]),
            Err(Bad::Damaged)
        );

        while project.pool.new_synth().is_ok() {}
        let mut chunk = [0; 128];
        odd_sound(&mut chunk, &[]);
        let (tag, content, _) = take_chunk(&chunk).unwrap().unwrap();
        assert_eq!(read_project(&mut project, tag, content), Err(Bad::Damaged));
    }

    #[test]
    fn a_project_the_core_cannot_hold_is_damaged() {
        let restored = |project: &mut Project, number| {
            project.pool.restore(
                SoundNumber(number),
                Label::new(),
                Engine::Synth,
                SOUND_DEFAULTS,
            );
        };
        // Each is written with good CRCs.
        let cases: [&dyn Fn(&mut Project); 14] = [
            &|project| project.signature = Signature { beats: 0, unit: 4 },
            &|project| project.signature = Signature { beats: 17, unit: 4 },
            &|project| project.signature = Signature { beats: 4, unit: 0 },
            &|project| project.signature = Signature { beats: 4, unit: 16 },
            &|project| project.patterns[0].bars = 0,
            &|project| project.patterns[0].bars = 3,
            &|project| project.patterns[0].bars = 128,
            &|project| {
                project.list.remove(0);
            },
            &|project| project.put(0, Some(SoundNumber(9))),
            &|project| {
                restored(project, 5);
                restored(project, 3);
            },
            &|project| restored(project, 0),
            &|project| {
                restored(project, 5);
                restored(project, 5);
            },
            // A sound the next new sound would number again.
            &|project| {
                restored(project, 5);
                project.pool.set_next(5);
            },
            // Between two keys of the list.
            &|project| project.tracks[0].slots[0].set(DELAY_TIME.id, 1_000),
        ];

        for (n, change) in cases.iter().enumerate() {
            let mut project = Box::new(NEW);
            change(&mut project);
            let mut read = Box::new(NEW);

            assert_eq!(
                read_chunks(&pages(&project, &NO_FILES, 512).concat(), |tag, content| {
                    read_project(&mut read, tag, content)
                }),
                Err(Bad::Damaged),
                "case {n}"
            );
        }
    }

    #[test]
    fn settings_come_back_with_the_last_and_next_project() {
        let mut settings = DeviceSettings::new();
        settings.set(VELOCITY.id, 0);
        settings.last_project = 3;
        settings.next_project = 7;
        let mut out = [0; 128];

        let size = write_settings(&settings, &mut out);

        assert_eq!(dump(&out[..size]), "GBOX 2, 1 chunks\nSETS 48\n");
        assert_eq!(read_settings(&out[..size]), Ok(settings));
        assert_eq!(DeviceSettings::new().last_project, 0);
        assert_eq!(DeviceSettings::new().next_project, 1);
    }

    #[test]
    fn settings_that_cannot_be_read_say_why() {
        let mut out = [0; 128];
        let size = write_settings(&DeviceSettings::new(), &mut out);
        let good = out;

        out[HEADER + 8] ^= 1;
        assert_eq!(read_settings(&out[..size]), Err(Bad::Damaged));
        assert_eq!(read_settings(&good[..size - 1]), Err(Bad::Damaged));
        assert_eq!(read_settings(&[]), Err(Bad::Damaged));
        out = good;
        out[4] = 3;
        assert_eq!(read_settings(&out[..size]), Err(Bad::Old));
    }

    #[test]
    fn dump_of_a_new_project_lists_its_chunks() {
        let pages = pages(&Box::new(NEW), &NO_FILES, 512);

        assert_eq!(
            dump(&pages.concat()),
            std::string::String::from("GBOX 2, 30 chunks\nPROJ 52\n")
                + &"TRAK 129\n".repeat(4)
                + &"SLOT 76\n".repeat(24)
                + "PATS 144\n"
        );
    }
}
