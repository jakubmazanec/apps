pub const VERSION: u32 = 1;
pub const HEADER: usize = 16;
const MAGIC: [u8; 4] = *b"GBOX";
/// A chunk's tag and length.
pub(crate) const CHUNK_HEAD: usize = 8;

pub type Tag = [u8; 4];
/// A chunk's tag, content and the bytes it takes.
pub type Chunk<'a> = (Tag, &'a [u8], usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bad {
    /// Another version of the format.
    Old,
    /// Not a groovebox file, cut short or failing a CRC.
    Damaged,
}

const TABLE: [u32; 256] = {
    let mut table = [0; 256];
    let mut byte = 0;
    while byte < 256 {
        let mut crc = byte as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 == 1 {
                crc >> 1 ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
            bit += 1;
        }
        table[byte] = crc;
        byte += 1;
    }
    table
};

/// A running CRC-32 (the IEEE one, as zip and PNG use).
#[derive(Clone, Copy)]
pub struct Crc(u32);

impl Crc {
    pub const fn new() -> Self {
        Self(!0)
    }

    pub fn add(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = TABLE[usize::from(self.0 as u8 ^ byte)] ^ self.0 >> 8;
        }
    }

    pub fn value(self) -> u32 {
        !self.0
    }
}

impl Default for Crc {
    fn default() -> Self {
        Self::new()
    }
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

pub(crate) fn crc_of(bytes: &[u8]) -> u32 {
    let mut crc = Crc::new();
    crc.add(bytes);
    crc.value()
}

/// The bytes a chunk of `length` content bytes takes: its head, the content padded to 4 and its
/// CRC. None when a damaged length overflows `usize`.
fn chunk_size(length: usize) -> Option<usize> {
    length.checked_add(CHUNK_HEAD + tail_size(length))
}

/// A chunk's tag and the length of its content.
pub(crate) fn chunk_head(tag: Tag, length: usize) -> [u8; CHUNK_HEAD] {
    let mut head = [0; CHUNK_HEAD];
    head[..4].copy_from_slice(&tag);
    head[4..].copy_from_slice(&(length as u32).to_le_bytes());
    head
}

/// The bytes that end a chunk of `length` content bytes: zero padding to 4 and the CRC.
pub(crate) fn tail_size(length: usize) -> usize {
    4 + (4 - length % 4) % 4
}

/// Writes the end of a chunk of `length` content bytes: its padding and the `crc` of its head and
/// content.
pub(crate) fn put_tail(out: &mut Writer<'_>, length: usize, crc: u32) {
    out.put(&[0; 3][..tail_size(length) - 4]);
    out.put(&crc.to_le_bytes());
}

/// Whether `tail`, the end of a chunk, holds the `crc` of its head and content.
pub(crate) fn tail_matches(tail: &[u8], crc: u32) -> bool {
    tail.ends_with(&crc.to_le_bytes())
}

pub fn write_header(out: &mut [u8], chunks: u32) {
    out[..4].copy_from_slice(&MAGIC);
    out[4..8].copy_from_slice(&VERSION.to_le_bytes());
    out[8..12].fill(0); // the sequence, reserved for part 2
    out[12..HEADER].copy_from_slice(&chunks.to_le_bytes());
}

/// The chunk count.
pub fn read_header(bytes: &[u8]) -> Result<u32, Bad> {
    if bytes.len() < HEADER || bytes[..4] != MAGIC {
        return Err(Bad::Damaged);
    }
    if u32_at(bytes, 4) != VERSION {
        return Err(Bad::Old);
    }
    Ok(u32_at(bytes, 12))
}

/// A whole chunk of `length` content bytes written by `content` at the start of `out`: the bytes
/// it takes, or none when it does not fit.
pub fn put_chunk(
    out: &mut [u8],
    tag: Tag,
    length: usize,
    content: impl FnOnce(&mut [u8]),
) -> Option<usize> {
    let size = chunk_size(length)?;
    let chunk = out.get_mut(..size)?;
    let content_end = CHUNK_HEAD + length;
    chunk[..CHUNK_HEAD].copy_from_slice(&chunk_head(tag, length));
    content(&mut chunk[CHUNK_HEAD..content_end]);
    let (body, tail) = chunk.split_at_mut(content_end);
    put_tail(&mut Writer(tail), length, crc_of(body));
    Some(size)
}

/// The chunk at the start of `bytes`: its tag, content and the bytes it takes; none while
/// `bytes` holds less than all of it.
pub fn take_chunk(bytes: &[u8]) -> Option<Result<Chunk<'_>, Bad>> {
    let length = u32_at(bytes.get(..CHUNK_HEAD)?, 4) as usize;
    let chunk = bytes.get(..chunk_size(length)?)?;
    let content_end = CHUNK_HEAD + length;
    if !tail_matches(&chunk[content_end..], crc_of(&chunk[..content_end])) {
        return Some(Err(Bad::Damaged));
    }
    Some(Ok((
        chunk[..4].try_into().unwrap(),
        &chunk[CHUNK_HEAD..content_end],
        chunk.len(),
    )))
}

/// A file of one chunk, `out` large enough for it: the bytes it takes.
pub fn put_file(out: &mut [u8], tag: Tag, length: usize, content: impl FnOnce(&mut [u8])) -> usize {
    write_header(out, 1);
    HEADER
        + put_chunk(&mut out[HEADER..], tag, length, content)
            .expect("the buffer holds the whole file")
}

/// Hands the tag and content of each chunk of the whole `file` to `chunk`. A file with fewer chunks
/// than its header counts is damaged, as is one with a cut or failing chunk or with bytes after the
/// last chunk.
pub fn read_chunks(
    file: &[u8],
    mut chunk: impl FnMut(Tag, &[u8]) -> Result<(), Bad>,
) -> Result<(), Bad> {
    let chunks = read_header(file)?;
    let mut rest = &file[HEADER..];
    for _ in 0..chunks {
        let (tag, content, size) = take_chunk(rest).ok_or(Bad::Damaged)??;
        chunk(tag, content)?;
        rest = &rest[size..];
    }
    if rest.is_empty() {
        Ok(())
    } else {
        Err(Bad::Damaged)
    }
}

/// Writes a chunk's content from its start.
pub struct Writer<'a>(pub &'a mut [u8]);

impl Writer<'_> {
    pub fn put(&mut self, bytes: &[u8]) {
        let (head, rest) = core::mem::take(&mut self.0).split_at_mut(bytes.len());
        head.copy_from_slice(bytes);
        self.0 = rest;
    }

    /// A length byte, then the bytes of `text`.
    pub fn text(&mut self, text: &str) {
        self.put(&[text.len() as u8]);
        self.put(text.as_bytes());
    }
}

/// Reads a chunk's content from its start; a chunk too short for what it is asked is damaged.
pub struct Reader<'a>(pub &'a [u8]);

impl<'a> Reader<'a> {
    pub fn bytes(&mut self, length: usize) -> Result<&'a [u8], Bad> {
        let (head, rest) = self.0.split_at_checked(length).ok_or(Bad::Damaged)?;
        self.0 = rest;
        Ok(head)
    }

    pub fn u8(&mut self) -> Result<u8, Bad> {
        Ok(self.bytes(1)?[0])
    }

    pub fn u16(&mut self) -> Result<u16, Bad> {
        Ok(u16::from_le_bytes(self.bytes(2)?.try_into().unwrap()))
    }

    pub fn u32(&mut self) -> Result<u32, Bad> {
        Ok(u32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))
    }

    /// What `Writer::text` wrote.
    pub fn text(&mut self) -> Result<&'a str, Bad> {
        let length = self.u8()?;
        core::str::from_utf8(self.bytes(usize::from(length))?).map_err(|_| Bad::Damaged)
    }
}

/// Every chunk of `file` as text, for inspection and diffing in tests.
#[cfg(test)]
pub fn dump(file: &[u8]) -> std::string::String {
    use core::fmt::Write;

    let mut text = std::string::String::new();
    writeln!(
        text,
        "GBOX {VERSION}, {} chunks",
        read_header(file).unwrap()
    )
    .unwrap();
    let mut rest = &file[HEADER..];
    while rest.len() >= CHUNK_HEAD {
        let length = u32_at(rest, 4) as usize;
        let damaged = if matches!(take_chunk(rest), Some(Ok(_))) {
            ""
        } else {
            " damaged"
        };
        writeln!(
            text,
            "{} {length}{damaged}",
            std::string::String::from_utf8_lossy(&rest[..4])
        )
        .unwrap();
        rest = chunk_size(length)
            .and_then(|size| rest.get(size..))
            .unwrap_or_default();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk_of_hello() -> [u8; 20] {
        let mut chunk = [0xAA; 20];
        put_chunk(&mut chunk, *b"TEST", 5, |content| {
            content.copy_from_slice(b"hello")
        })
        .unwrap();
        chunk
    }

    #[test]
    fn crc_matches_the_check_value() {
        let mut crc = Crc::new();
        crc.add(b"1234");
        crc.add(b"56789");
        assert_eq!(crc.value(), 0xCBF4_3926);
    }

    #[test]
    fn a_chunk_is_padded_to_four_and_ends_with_its_crc() {
        let mut out = [0xAA; 24];
        let taken = put_chunk(&mut out, *b"TEST", 5, |content| {
            content.copy_from_slice(b"hello")
        })
        .unwrap();

        assert_eq!(taken, 8 + 8 + 4);
        assert_eq!(&out[..13], b"TEST\x05\0\0\0hello");
        assert_eq!(out[13..16], [0; 3]);
        let mut crc = Crc::new();
        crc.add(&out[..13]);
        assert_eq!(out[16..20], crc.value().to_le_bytes());
        assert_eq!(out[20..], [0xAA; 4]);
    }

    #[test]
    fn take_chunk_gives_back_what_put_chunk_wrote() {
        for length in 0..=9 {
            let mut out = [0xAA; 32];
            let written = put_chunk(&mut out, *b"TEST", length, |content| content.fill(7)).unwrap();

            let (tag, content, taken) = take_chunk(&out).unwrap().unwrap();

            assert_eq!(tag, *b"TEST");
            assert_eq!(content, &[7; 9][..length]);
            assert_eq!(taken, written);
        }
    }

    #[test]
    fn take_chunk_waits_for_the_whole_chunk() {
        let chunk = chunk_of_hello();
        for prefix in 0..chunk.len() {
            assert!(take_chunk(&chunk[..prefix]).is_none(), "prefix {prefix}");
        }
        assert!(take_chunk(&chunk).is_some());
    }

    #[test]
    fn a_flipped_byte_damages_the_chunk() {
        let chunk = chunk_of_hello();
        for at in 0..8 + 5 {
            let mut flipped = chunk;
            flipped[at] ^= 1;

            let taken = take_chunk(&flipped);

            // A longer length asks for bytes the chunk does not have, so it waits.
            if (4..8).contains(&at) {
                assert!(matches!(taken, None | Some(Err(Bad::Damaged))), "byte {at}");
            } else {
                assert!(matches!(taken, Some(Err(Bad::Damaged))), "byte {at}");
            }
        }
    }

    #[test]
    fn another_version_is_old() {
        let mut header = [0; HEADER];
        write_header(&mut header, 3);
        assert_eq!(read_header(&header), Ok(3));

        for version in [0, VERSION + 1] {
            header[4..8].copy_from_slice(&u32::to_le_bytes(version));
            assert_eq!(read_header(&header), Err(Bad::Old));
        }
    }

    #[test]
    fn a_wrong_magic_or_short_header_is_damaged() {
        let mut header = [0; HEADER];
        write_header(&mut header, 3);

        let mut wrong = header;
        wrong[0] = b'X';
        assert_eq!(read_header(&wrong), Err(Bad::Damaged));
        assert_eq!(read_header(&header[..HEADER - 1]), Err(Bad::Damaged));
        assert_eq!(read_header(&[]), Err(Bad::Damaged));
    }

    #[test]
    fn put_chunk_refuses_what_does_not_fit() {
        let mut out = [0; 20];

        assert_eq!(
            put_chunk(&mut out[..19], *b"TEST", 5, |_| unreachable!()),
            None
        );
        assert_eq!(put_chunk(&mut out, *b"TEST", 5, |_| {}), Some(20));
    }

    #[test]
    fn a_reader_takes_from_the_front_and_a_short_chunk_is_damaged() {
        let mut out = [0; 10];
        let mut writer = Writer(&mut out);
        writer.put(&[1]);
        writer.put(&2u16.to_le_bytes());
        writer.put(&3u32.to_le_bytes());
        writer.text("hi");
        assert!(writer.0.is_empty());

        let mut reader = Reader(&out);
        assert_eq!(reader.u8(), Ok(1));
        assert_eq!(reader.u16(), Ok(2));
        assert_eq!(reader.u32(), Ok(3));
        assert_eq!(reader.text(), Ok("hi"));
        assert_eq!(reader.u8(), Err(Bad::Damaged));
        assert_eq!(Reader(&[5, b'a']).text(), Err(Bad::Damaged));
        assert_eq!(Reader(&[1, 0xFF]).text(), Err(Bad::Damaged));
    }

    #[test]
    fn a_whole_file_holds_the_chunks_its_header_counts_and_no_more() {
        let mut file = [0; 64];
        let one = put_file(&mut file, *b"ONE ", 3, |content| content.fill(1));
        let both = one + put_chunk(&mut file[one..], *b"TWO ", 0, |_| {}).unwrap();
        let read = |file: &[u8]| read_chunks(file, |_, _| Ok(()));

        assert_eq!(one, HEADER + 8 + 4 + 4);
        assert_eq!(read(&file[..one]), Ok(()));
        // The header counts one chunk, so another after it is too much.
        assert_eq!(read(&file[..both]), Err(Bad::Damaged));
        write_header(&mut file, 2);
        assert_eq!(read(&file[..both]), Ok(()));
        assert_eq!(read(&file[..one]), Err(Bad::Damaged));
        assert_eq!(read(&file[..both - 1]), Err(Bad::Damaged));

        let mut tags = std::vec::Vec::new();
        read_chunks(&file[..both], |tag, _| {
            tags.push(tag);
            Ok(())
        })
        .unwrap();
        assert_eq!(tags, [*b"ONE ", *b"TWO "]);

        // What the closure says passes on, unless the CRC fails first.
        let old = |file: &[u8]| read_chunks(file, |_, _| Err(Bad::Old));
        assert_eq!(old(&file[..both]), Err(Bad::Old));
        file[HEADER + 8] ^= 1;
        assert_eq!(old(&file[..both]), Err(Bad::Damaged));
    }

    #[test]
    fn dump_lists_the_header_and_each_chunk() {
        let mut file = [0; 80];
        write_header(&mut file, 3);
        let mut end = HEADER;
        for (tag, length) in [(*b"PROJ", 6), (*b"SOUN", 0), (*b"TRAK", 5)] {
            end += put_chunk(&mut file[end..], tag, length, |content| content.fill(1)).unwrap();
        }
        file[end - 12] ^= 1; // the last chunk's first content byte

        assert_eq!(
            dump(&file[..end]),
            "GBOX 1, 3 chunks\nPROJ 6\nSOUN 0\nTRAK 5 damaged\n"
        );
    }
}
