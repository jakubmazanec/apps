//! Pattern files (S3): a `NOTE` chunk for each track, streamed through the I/O buffer in pages.

use super::curve::{self, POINTS};
use super::note::{Key, Note};
use super::tree::Cursor;
use super::{Block, NoteReader, Tree};
use crate::format::{
    Bad, CHUNK_HEAD, Crc, HEADER, Reader, Writer, chunk_head, put_tail, read_header, tail_matches,
    tail_size, write_header,
};

const TRACKS: usize = 4;
/// A chunk's content starts with its track and three zero bytes.
const CONTENT_HEAD: usize = 4;
const START: usize = CHUNK_HEAD + CONTENT_HEAD;
/// The bytes of a note, and of each of its points.
const RECORD: usize = 16;
const POINT: usize = 3;

/// The points of `note`'s curve, in the order they were kept.
fn points<'a>(reader: &'a NoteReader<'_>, note: Note) -> impl Iterator<Item = (u16, u8)> + 'a {
    note.curve
        .into_iter()
        .flat_map(move |block| curve::points(reader.block(block)))
}

/// Writes a pattern's four trees, which the caller holds until the file is whole.
pub struct PatternWriter {
    tracks: [Tree; TRACKS],
    /// The content bytes of each track's chunk.
    lengths: [u32; TRACKS],
    /// The chunk being written; 4 once the file is whole.
    track: usize,
    /// At the next note of the chunk, none before the chunk's head is written.
    cursor: Option<Cursor>,
    /// Over the head and content of the chunk written so far.
    crc: Crc,
}

impl PatternWriter {
    pub fn new(tracks: [Tree; TRACKS], reader: &NoteReader<'_>) -> Self {
        Self {
            tracks,
            lengths: tracks.map(|tree| {
                let records: usize = reader
                    .notes(tree, Key::at(0, 0))
                    .map(|note| RECORD + POINT * points(reader, note).count())
                    .sum();
                (CONTENT_HEAD + records) as u32
            }),
            track: 0,
            cursor: None,
            crc: Crc::new(),
        }
    }

    /// Fills `out` from its start with whole records, a head or an end; `out` must hold the
    /// biggest of them, a note with a full curve. Gives the bytes, 0 once the file is whole.
    pub fn fill(&mut self, reader: &NoteReader<'_>, out: &mut [u8]) -> usize {
        let mut at = 0;
        while self.track < TRACKS {
            let length = self.lengths[self.track] as usize;
            let room = out.len() - at;
            let Some(cursor) = &mut self.cursor else {
                let first = self.track == 0;
                if room < START + if first { HEADER } else { 0 } {
                    break;
                }
                if first {
                    write_header(&mut out[at..], TRACKS as u32);
                    at += HEADER;
                }
                let start = &mut out[at..at + START];
                let mut fields = Writer(&mut *start);
                fields.put(&chunk_head(*b"NOTE", length));
                fields.put(&[self.track as u8, 0, 0, 0]);
                self.crc = Crc::new();
                self.crc.add(start);
                at += START;
                self.cursor = Some(reader.seek(self.tracks[self.track], Key::at(0, 0)));
                continue;
            };
            let Some(note) = reader.peek(cursor) else {
                let size = tail_size(length);
                if room < size {
                    break;
                }
                put_tail(
                    &mut Writer(&mut out[at..at + size]),
                    length,
                    self.crc.value(),
                );
                at += size;
                self.track += 1;
                self.cursor = None;
                continue;
            };
            let count = points(reader, note).count();
            let size = RECORD + POINT * count;
            if room < size {
                break;
            }
            let record = &mut out[at..at + size];
            let mut fields = Writer(&mut *record);
            // The 2 bytes that name a curve's block in a leaf count its points here.
            fields.put(
                &Note {
                    curve: Some(count as Block),
                    ..note
                }
                .to_bytes(),
            );
            for (ticks, value) in points(reader, note) {
                fields.put(&ticks.to_le_bytes());
                fields.put(&[value]);
            }
            self.crc.add(record);
            at += size;
            reader.advance(cursor);
        }
        at
    }
}

/// Reads a pattern file from the bytes of its pages.
pub struct PatternReader {
    /// The chunks yet to start, none before the header is read.
    chunks: Option<u32>,
    /// The track of the chunk being read, none for a chunk of another tag, which is skipped.
    track: Option<u8>,
    /// The content bytes left in the chunk.
    left: usize,
    /// The padding and CRC bytes that end the chunk, 0 between chunks.
    tail: usize,
    /// Over the head and content of the chunk read so far.
    crc: Crc,
}

impl PatternReader {
    pub const fn new() -> Self {
        Self {
            chunks: None,
            track: None,
            left: 0,
            tail: 0,
            crc: Crc::new(),
        }
    }

    /// Takes the header, then the whole records at the start of `bytes`, the file's next bytes,
    /// calling `note` with each note's track, the note (no curve) and its points. Gives the bytes
    /// taken. A note comes before its chunk's CRC is read, so a damaged file gives some. A chunk of
    /// another tag is skipped, its CRC read all the same (S2).
    pub fn take(
        &mut self,
        bytes: &[u8],
        mut note: impl FnMut(u8, Note, &[[u8; 3]]),
    ) -> Result<usize, Bad> {
        let mut at = 0;
        loop {
            let rest = &bytes[at..];
            at += match self.chunks {
                None => {
                    let Some(header) = rest.get(..HEADER) else {
                        break;
                    };
                    self.chunks = Some(read_header(header)?);
                    HEADER
                }
                Some(_) if self.left > 0 => match self.track {
                    None => {
                        let skipped = &rest[..rest.len().min(self.left)];
                        if skipped.is_empty() {
                            break;
                        }
                        self.crc.add(skipped);
                        self.left -= skipped.len();
                        skipped.len()
                    }
                    Some(track) => {
                        let Some(head) = rest.first_chunk::<RECORD>() else {
                            break;
                        };
                        // The 2 bytes that name a curve's block in a leaf count its points here.
                        let counted = Note::from_bytes(head);
                        let points = counted
                            .curve
                            .filter(|&points| usize::from(points) <= POINTS)
                            .ok_or(Bad::Damaged)?;
                        let size = RECORD + POINT * usize::from(points);
                        if size > self.left {
                            return Err(Bad::Damaged);
                        }
                        let Some(record) = rest.get(..size) else {
                            break;
                        };
                        self.crc.add(record);
                        self.left -= size;
                        note(
                            track,
                            Note {
                                curve: None,
                                ..counted
                            },
                            record[RECORD..].as_chunks().0,
                        );
                        size
                    }
                },
                Some(_) if self.tail > 0 => {
                    let Some(tail) = rest.get(..self.tail) else {
                        break;
                    };
                    if !tail_matches(tail, self.crc.value()) {
                        return Err(Bad::Damaged);
                    }
                    self.tail = 0;
                    tail.len()
                }
                Some(0) => {
                    return if rest.is_empty() {
                        Ok(at)
                    } else {
                        Err(Bad::Damaged)
                    };
                }
                Some(chunks) => {
                    let Some(head) = rest.get(..CHUNK_HEAD) else {
                        break;
                    };
                    let mut fields = Reader(head);
                    let (tag, length) = (fields.bytes(4)?, fields.u32()? as usize);
                    // Only a chunk of the known tag starts with a track.
                    let content_head = if tag == b"NOTE" { CONTENT_HEAD } else { 0 };
                    let Some(start) = rest.get(..CHUNK_HEAD + content_head) else {
                        break;
                    };
                    self.track = (content_head > 0).then(|| start[CHUNK_HEAD]);
                    if self.track.is_some_and(|track| usize::from(track) >= TRACKS) {
                        return Err(Bad::Damaged);
                    }
                    self.left = length.checked_sub(content_head).ok_or(Bad::Damaged)?;
                    self.tail = tail_size(length);
                    self.crc = Crc::new();
                    self.crc.add(start);
                    self.chunks = Some(chunks - 1);
                    start.len()
                }
            };
        }
        Ok(at)
    }

    /// Whether every chunk has been read to its CRC.
    pub fn done(&self) -> bool {
        self.chunks == Some(0) && self.left == 0 && self.tail == 0
    }
}

impl Default for PatternReader {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extras::Extras;
    use crate::format::{HEADER, dump, put_chunk, take_chunk, write_header};
    use crate::project::pool::SoundNumber;
    use crate::store::curve::{self, Curve, POINTS};
    use crate::store::note::Key;
    use crate::store::{NoteRam, Store};
    use std::vec::Vec;

    /// A note as `take` gives it: its track, the note without a curve and its points.
    type Given = (u8, Note, Vec<[u8; 3]>);

    /// The most bytes a record takes.
    const BIGGEST: usize = 16 + 3 * POINTS;

    fn note(bar: u16, place: u16, sound: u32, pitch: u8) -> Note {
        Note {
            bar,
            place,
            length: 480,
            sound: SoundNumber(sound),
            pitch,
            velocity: 100,
            curve: None,
            extras: Extras::NEW,
        }
    }

    /// `note` with a curve of `points` points, each kept as the spacing passes.
    fn with_curve(store: &mut Store<'_>, note: Note, points: u8) -> Note {
        let mut curve = Curve::start(store, 60, 1).unwrap();
        for n in 2..=points {
            curve.point(store, 60 * u64::from(n), n);
        }
        Note {
            curve: Some(curve.block()),
            ..note
        }
    }

    /// Holds a tree of `tree` and `note`.
    fn insert(store: &mut Store<'_>, tree: &mut Tree, note: Note) {
        let (next, _) = store.insert(*tree, note);
        store.hold(next);
        store.release(*tree, None);
        *tree = next;
    }

    /// A held tree of `notes`, each inserted into the tree of the ones before.
    fn build(store: &mut Store<'_>, notes: impl IntoIterator<Item = Note>) -> Tree {
        let mut tree = Tree(None);
        for note in notes {
            insert(store, &mut tree, note);
        }
        tree
    }

    /// The notes of `trees` as `take` should give them: in key order, per track.
    fn expected(store: &Store<'_>, trees: [Tree; 4]) -> Vec<Given> {
        let reader = store.reader();
        let mut given = Vec::new();
        for (track, tree) in trees.into_iter().enumerate() {
            for note in reader.notes(tree, Key::at(0, 0)) {
                let points = note
                    .curve
                    .into_iter()
                    .flat_map(|block| curve::points(reader.block(block)))
                    .map(|(ticks, value)| {
                        let [low, high] = ticks.to_le_bytes();
                        [low, high, value]
                    })
                    .collect();
                given.push((
                    track as u8,
                    Note {
                        curve: None,
                        ..note
                    },
                    points,
                ));
            }
        }
        given
    }

    /// The file of `trees` as `fill` writes it into pages of `page` bytes, each page's bytes in
    /// turn.
    fn pages(store: &Store<'_>, trees: [Tree; 4], page: usize) -> Vec<Vec<u8>> {
        let reader = store.reader();
        let mut writer = PatternWriter::new(trees, &reader);
        let mut pages = Vec::new();
        loop {
            let mut out = std::vec![0xAA; page];
            let written = writer.fill(&reader, &mut out);
            if written == 0 {
                return pages;
            }
            out.truncate(written);
            pages.push(out);
        }
    }

    /// What `take` gives for `pieces` fed in turn, and how the file ended: a file that is not whole
    /// is damaged. The bytes that `take` leaves are fed again with the next piece.
    fn read<'a>(pieces: impl IntoIterator<Item = &'a [u8]>) -> (Vec<Given>, Result<(), Bad>) {
        let mut reader = PatternReader::new();
        let (mut given, mut waiting) = (Vec::new(), Vec::new());
        for piece in pieces {
            waiting.extend_from_slice(piece);
            let taken = reader.take(&waiting, |track, note, points| {
                given.push((track, note, points.to_vec()));
            });
            match taken {
                Ok(taken) => waiting.drain(..taken),
                Err(bad) => return (given, Err(bad)),
            };
            assert!(waiting.len() < BIGGEST, "{} bytes wait", waiting.len());
        }
        let ended = if reader.done() && waiting.is_empty() {
            Ok(())
        } else {
            Err(Bad::Damaged)
        };
        (given, ended)
    }

    /// Where each chunk of `file` starts, then where the file ends.
    fn chunk_starts(file: &[u8]) -> Vec<usize> {
        let mut starts = std::vec![HEADER];
        while starts[starts.len() - 1] < file.len() {
            let at = starts[starts.len() - 1];
            starts.push(at + take_chunk(&file[at..]).unwrap().unwrap().2);
        }
        starts
    }

    #[test]
    fn a_pattern_comes_back_note_for_note() {
        let ram = NoteRam::boxed();
        // SAFETY: the test is the only store.
        let mut store = unsafe { ram.store() };
        // A chord on one key, inserted last first.
        let chord = (0..3).map(|n| note(0, 0, 1, 60 + 4 * n)).rev();
        let track_0 = build(&mut store, chord.chain([note(2, 480, 1, 40)]));
        // A curve of one point, many notes and the last bar and place.
        let curved = with_curve(&mut store, note(1, 0, 2, 50), 1);
        let track_1 = build(
            &mut store,
            (0..60)
                .map(|n| note(n, 120 * n, 1, 60))
                .chain([curved, note(u16::MAX, 0x7FFF, 3, 127)]),
        );
        let (full, short) = (
            with_curve(&mut store, note(0, 0, 1, 60), POINTS as u8),
            with_curve(&mut store, note(0, 0, 1, 61), 2),
        );
        let track_2 = build(&mut store, [full, short]);
        let track_3 = build(
            &mut store,
            [Note {
                length: 0x1F_FFFF,
                velocity: 127,
                extras: Extras {
                    condition: 40,
                    hits: 8,
                    shape: 2,
                },
                ..note(3, 0x7FFF, u32::MAX, 127)
            }],
        );
        let trees = [track_0, track_1, track_2, track_3];

        let file = pages(&store, trees, 1_024).concat();

        // Whatever the page, from the least that holds a record, the file is the same.
        for page in [BIGGEST, 4_096, 65_536] {
            assert_eq!(pages(&store, trees, page).concat(), file, "page {page}");
        }
        let notes = expected(&store, trees);
        for cut in [1, 100, 333, 512, file.len()] {
            let (given, ended) = read(file.chunks(cut));
            assert_eq!(ended, Ok(()), "cut {cut}");
            assert_eq!(given, notes, "cut {cut}");
        }
        let curves = notes
            .iter()
            .map(|(_, _, points)| points.len())
            .filter(|&points| points > 0)
            .collect::<Vec<_>>();
        assert_eq!(curves, [1, 169, 2]);
    }

    #[test]
    fn a_dense_pattern_crosses_many_pages() {
        let ram = NoteRam::boxed();
        // SAFETY: the test is the only store.
        let mut store = unsafe { ram.store() };
        let mut trees = [Tree(None); 4];
        for n in 0..20_000_u32 {
            let note = note((n / 100) as u16, (n % 100) as u16 * 10, 1, 60);
            let note = if n % 10 == 0 {
                with_curve(&mut store, note, 50)
            } else {
                note
            };
            insert(&mut store, &mut trees[(n / 10 % 4) as usize], note);
        }

        let pages = pages(&store, trees, 65_536);

        assert!(pages.len() >= 9, "{} pages", pages.len());
        let (given, ended) = read(pages.iter().map(Vec::as_slice));
        assert_eq!(ended, Ok(()));
        assert_eq!(given.len(), 20_000);
        assert_eq!(given, expected(&store, trees));
    }

    #[test]
    fn a_damaged_note_chunk_fails_at_its_end() {
        let ram = NoteRam::boxed();
        // SAFETY: the test is the only store.
        let mut store = unsafe { ram.store() };
        let trees = [0, 1, 2, 3].map(|track| {
            let notes = (0..5).map(|n| note(n, 0, 1, 60 + track));
            let curved = with_curve(&mut store, note(9, 0, 1, 60), 20);
            build(&mut store, notes.chain([curved]))
        });
        let mut file = pages(&store, trees, 4_096).concat();
        let starts = chunk_starts(&file);
        let (track_2, track_2_end) = (starts[2], starts[3]);
        // The first note's pitch.
        file[track_2 + START + 12] ^= 1;
        let mut given = Vec::new();
        let mut reader = PatternReader::new();
        let mut give = |track, note, points: &[[u8; 3]]| given.push((track, note, points.to_vec()));

        let taken = reader.take(&file[..track_2_end - 1], &mut give).unwrap();
        let ended = reader.take(&file[taken..track_2_end], &mut give);

        assert_eq!(ended, Err(Bad::Damaged));
        // The notes of track 2 came too, before its CRC; those of track 3 never.
        let first_two = |given: &[Given]| {
            given
                .iter()
                .filter(|(track, ..)| *track < 2)
                .cloned()
                .collect::<Vec<_>>()
        };
        assert_eq!(first_two(&given), first_two(&expected(&store, trees)));
        assert_eq!(given.last().map(|g| g.0), Some(2));
    }

    #[test]
    fn an_unknown_chunk_is_skipped_but_its_crc_is_read() {
        let ram = NoteRam::boxed();
        // SAFETY: the test is the only store.
        let mut store = unsafe { ram.store() };
        let trees = [0, 1, 2, 3].map(|track| {
            let notes = (0..5).map(|n| note(n, 0, 1, 60 + track));
            build(&mut store, notes)
        });
        let file = pages(&store, trees, 4_096).concat();
        let between_1_and_2 = chunk_starts(&file)[2];
        let with_unknown = |length: usize| {
            let mut unknown = std::vec![0; length + 16];
            let size = put_chunk(&mut unknown, *b"TEXT", length, |content| {
                for (n, byte) in content.iter_mut().enumerate() {
                    *byte = n as u8;
                }
            })
            .unwrap();
            let mut file = file.clone();
            file.splice(
                between_1_and_2..between_1_and_2,
                unknown[..size].iter().copied(),
            );
            // The unknown chunk counts as one of the header's chunks.
            write_header(&mut file, 5);
            file
        };
        let notes = expected(&store, trees);

        for length in [0, 3, 1_000] {
            let file = with_unknown(length);
            for cut in [1, 100, 333, file.len()] {
                assert_eq!(
                    read(file.chunks(cut)),
                    (notes.clone(), Ok(())),
                    "length {length} cut {cut}"
                );
            }
        }
        let mut damaged = with_unknown(1_000);
        damaged[between_1_and_2 + CHUNK_HEAD + 500] ^= 1;
        let (given, ended) = read(damaged.chunks(100));
        assert_eq!(ended, Err(Bad::Damaged));
        // It fails at the unknown chunk's end: the notes of tracks 0 and 1 came, none after.
        let first_two = notes.iter().filter(|(track, ..)| *track < 2).cloned();
        assert_eq!(given, first_two.collect::<Vec<_>>());
    }

    #[test]
    fn an_empty_track_writes_an_empty_chunk() {
        let ram = NoteRam::boxed();
        // SAFETY: the test is the only store.
        let mut store = unsafe { ram.store() };
        let one = build(&mut store, [note(0, 0, 1, 60)]);
        let trees = [one, Tree(None), one, Tree(None)];

        let file = pages(&store, trees, 1_024).concat();

        assert_eq!(
            dump(&file),
            "GBOX 2, 4 chunks\nNOTE 20\nNOTE 4\nNOTE 20\nNOTE 4\n"
        );
        let second = HEADER + take_chunk(&file[HEADER..]).unwrap().unwrap().2;
        assert_eq!(
            take_chunk(&file[second..]).unwrap().unwrap().1,
            [1, 0, 0, 0]
        );
        let (given, ended) = read([file.as_slice()]);
        assert_eq!(ended, Ok(()));
        assert_eq!(given.iter().map(|g| g.0).collect::<Vec<_>>(), [0, 2]);
    }

    #[test]
    fn the_file_depends_on_the_notes_alone() {
        let ram = NoteRam::boxed();
        // SAFETY: the test is the only store.
        let mut store = unsafe { ram.store() };
        let notes = |store: &mut Store<'_>| {
            let curved = with_curve(store, note(50, 100, 1, 60), 7);
            (0..100)
                .map(|n| note(n, 0, 1, 60))
                .chain([curved])
                .collect::<Vec<_>>()
        };
        let all = notes(&mut store);
        let forward = build(&mut store, all);
        let all = notes(&mut store);
        let backward = build(&mut store, all.into_iter().rev());

        let file = |tree| pages(&store, [tree, Tree(None), tree, Tree(None)], 4_096).concat();

        assert_eq!(file(forward), file(backward));
    }

    #[test]
    fn a_file_that_makes_no_sense_is_damaged() {
        let record = |points: u16| {
            Note {
                curve: Some(points),
                ..note(0, 0, 1, 60)
            }
            .to_bytes()
        };
        let file_of = |chunks: &[([u8; 4], Vec<u8>)]| {
            let mut file = std::vec![0; HEADER];
            write_header(&mut file, chunks.len() as u32);
            for (tag, content) in chunks {
                let mut chunk = std::vec![0; content.len() + 20];
                let size = put_chunk(&mut chunk, *tag, content.len(), |bytes| {
                    bytes.copy_from_slice(content);
                })
                .unwrap();
                file.extend_from_slice(&chunk[..size]);
            }
            file
        };
        let note_chunk = |bytes: &[&[u8]]| (*b"NOTE", bytes.concat());
        let bad = |file: &[u8]| read([file]).1;
        let valid = file_of(&[note_chunk(&[&[1, 0, 0, 0], &record(0)])]);
        assert_eq!(read([valid.as_slice()]).1, Ok(()));

        let points = [0; 3 * 170];
        let cases = [
            // A track the pattern has not got.
            file_of(&[note_chunk(&[&[4, 0, 0, 0]])]),
            // A chunk too short for its track.
            file_of(&[note_chunk(&[&[0, 0]])]),
            // A record cut short by its chunk, and one with more points than a curve holds.
            file_of(&[note_chunk(&[&[0; 4], &record(0)[..15]])]),
            file_of(&[note_chunk(&[&[0; 4], &record(2), &points[..5]])]),
            file_of(&[note_chunk(&[&[0; 4], &record(170), &points])]),
            // A byte after the last chunk.
            [valid.as_slice(), &[0]].concat(),
        ];
        for (n, file) in cases.iter().enumerate() {
            assert_eq!(bad(file), Err(Bad::Damaged), "case {n}");
        }
        let mut old = valid;
        old[4] = 3;
        assert_eq!(bad(&old), Err(Bad::Old));
    }
}
