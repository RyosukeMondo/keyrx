//! What kbdaddid tells about its keyboards, from the description in
//! `docs/rebuild/24-windows-keyboards.md`. Nothing of it was run here.

/// The answer to `IOCTL_KBDADDID_LIST_DEVICES`, packed: a count, then this for
/// each keyboard: number, has a map, map is on, hardware id, uses the map for all.
const COUNT: usize = 4;
const LETTERS: usize = 256;
const ENTRY: usize = 3 * 4 + LETTERS * 2 + 4;
/// More keyboards than anybody has: a larger answer is not one.
pub const MOST: usize = 256;
/// Room for that.
pub const ANSWER: usize = COUNT + MOST * ENTRY;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Listed {
    /// `None`: not decided yet, or the driver has no licence.
    pub number: Option<u16>,
    /// The same for all keyboards of one model.
    pub hardware_id: String,
    /// The driver itself gives keys other meanings, before keyrx sees them.
    pub changes_keys: bool,
}

/// `None` if anything is not as described: then there is no list, and no mark
/// counts.
#[must_use]
pub fn read(answer: &[u8]) -> Option<Vec<Listed>> {
    let (count, entries) = answer.split_first_chunk::<COUNT>()?;
    let count = usize::try_from(u32::from_le_bytes(*count)).ok()?;
    if count > MOST || entries.len() != count * ENTRY {
        return None;
    }
    entries.chunks_exact(ENTRY).map(entry).collect()
}

fn entry(bytes: &[u8]) -> Option<Listed> {
    let (numbers, rest) = bytes.split_at_checked(3 * 4)?;
    let (id, _) = rest.split_at_checked(LETTERS * 2)?;
    let mut numbers = numbers.chunks_exact(4).map(|four| {
        four.iter()
            .rev()
            .fold(0u32, |all, byte| all << 8 | u32::from(*byte))
    });
    let (value, _has_map, map_on) = (numbers.next()?, numbers.next()?, numbers.next()?);
    if value & 0xFFFF != 0 {
        return None;
    }
    let letters = id.chunks_exact(2).map(|two| {
        two.iter()
            .rev()
            .fold(0u16, |all, byte| all << 8 | u16::from(*byte))
    });
    let letters: Vec<u16> = letters.collect();
    // Without an end the text is not what it should be.
    let end = letters.iter().position(|letter| *letter == 0)?;
    let number = (value >> 16) as u16;
    Some(Listed {
        number: (number != 0).then_some(number),
        hardware_id: String::from_utf16(letters.get(..end)?).ok()?,
        changes_keys: map_on != 0,
    })
}

/// The number kbdaddid makes from an instance path: 16-bit FNV-1a over the
/// bytes of its UTF-16. With it the list, which knows only the model, leads to
/// one keyboard.
#[must_use]
pub fn number_of(instance_path: &str) -> u16 {
    let bytes = instance_path.encode_utf16().flat_map(u16::to_le_bytes);
    bytes.fold(0x9DC5, |hash: u16, byte| {
        (hash ^ u16::from(byte)).wrapping_mul(0x0193)
    })
}
