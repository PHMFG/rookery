use std::fs::File;
use std::io::Read;
use std::ops::{Deref, Range};
use std::path::Path;
use std::sync::Arc;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use rookery_macos::Block;

use crate::model::Wanted;

const PIECE: usize = 4 * 1024 * 1024;

#[derive(Clone)]
pub(crate) struct Bytes {
    memory: Arc<Block<u8>>,
    range: Range<usize>,
}

impl Bytes {
    pub fn read(path: &Path, wanted: Wanted) -> Option<Self> {
        let mut file = File::open(path).ok()?;
        let length = usize::try_from(file.metadata().ok()?.len()).ok()?;
        let mut memory = Block::zeroed(length)?;
        for piece in memory.chunks_mut(PIECE) {
            if !wanted() {
                return None;
            }
            file.read_exact(piece).ok()?;
        }
        Some(Self {
            memory: Arc::new(memory),
            range: 0..length,
        })
    }

    pub fn from_data_uri(uri: &str) -> Option<Self> {
        let (_, data) = uri.strip_prefix("data:")?.split_once(";base64,")?;
        let mut memory = Block::zeroed(base64::decoded_len_estimate(data.len()))?;
        let length = BASE64_STANDARD.decode_slice(data, &mut memory).ok()?;
        Some(Self {
            memory: Arc::new(memory),
            range: 0..length,
        })
    }

    pub fn part(&self, start: usize, length: usize) -> Option<Self> {
        let end = start.checked_add(length)?;
        self.get(start..end)?;
        let first = self.range.start;
        Some(Self {
            memory: Arc::clone(&self.memory),
            range: first + start..first + end,
        })
    }

    pub fn from(&self, start: usize) -> Option<Self> {
        self.part(start, self.len().checked_sub(start)?)
    }
}

impl Deref for Bytes {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.memory[self.range.clone()]
    }
}
