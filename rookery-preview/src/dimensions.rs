use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const TRACK_CONTAINER_BOXES: [&[u8; 4]; 2] = [b"moov", b"trak"];
const TRACK_HEADER_BOX: &[u8; 4] = b"tkhd";
const BOX_HEADER: u64 = 8;
const LONG_SIZE: u64 = 8;
const LARGEST_TRACK_HEADER: u64 = 256;

pub(crate) fn of_image(path: &Path) -> Option<(u32, u32)> {
    let dimensions = imagesize::size(path).ok()?;
    Some((
        side(u32::try_from(dimensions.width).ok()?),
        side(u32::try_from(dimensions.height).ok()?),
    ))
}

const fn side(length: u32) -> u32 {
    length.cast_signed().unsigned_abs()
}

pub(crate) fn of_video(path: &Path) -> Option<(u32, u32)> {
    let mut file = File::open(path).ok()?;
    let end = file.metadata().ok()?.len();
    find_track_header(&mut file, 0, end)
}

fn find_track_header(file: &mut File, mut offset: u64, end: u64) -> Option<(u32, u32)> {
    while offset.checked_add(BOX_HEADER)? <= end {
        file.seek(SeekFrom::Start(offset)).ok()?;
        let mut header = [0; 8];
        file.read_exact(&mut header).ok()?;
        let [a, b, c, d, name @ ..] = header;
        let mut start = offset + BOX_HEADER;
        let after = match u32::from_be_bytes([a, b, c, d]) {
            0 => end,
            1 => {
                let mut long_size = [0; 8];
                file.read_exact(&mut long_size).ok()?;
                start += LONG_SIZE;
                offset.checked_add(u64::from_be_bytes(long_size))?
            }
            size => offset + u64::from(size),
        };
        if after <= offset || after > end {
            return None;
        }
        if &name == TRACK_HEADER_BOX {
            return read_track_header(file, start, after);
        }
        if TRACK_CONTAINER_BOXES.contains(&&name)
            && let Some(dimensions) = find_track_header(file, start, after)
        {
            return Some(dimensions);
        }
        offset = after;
    }
    None
}

fn read_track_header(file: &mut File, start: u64, end: u64) -> Option<(u32, u32)> {
    let size = end
        .checked_sub(start)
        .filter(|bytes| *bytes <= LARGEST_TRACK_HEADER)?;
    let mut track = vec![0; usize::try_from(size).ok()?];
    file.seek(SeekFrom::Start(start)).ok()?;
    file.read_exact(&mut track).ok()?;
    let [a, b, _, _, c, d, _, _] = *track.last_chunk::<8>()?;
    let dimensions = (
        u32::from(u16::from_be_bytes([a, b])),
        u32::from(u16::from_be_bytes([c, d])),
    );
    (dimensions.0 > 0 && dimensions.1 > 0).then_some(dimensions)
}
