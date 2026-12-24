use std::fs::File;
use std::io::{Read, Write};
use std::ops::ControlFlow;
use std::path::Path;

use blake3::Hasher;

use crate::network::Network;
use crate::{Error, Release};

const CHUNK_SIZE: usize = 256 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateStage {
    Downloading { received: u64, total: u64 },
    Extracting,
    Verifying,
    Installing,
}

pub(crate) fn report_stage(
    on_progress: &mut impl FnMut(UpdateStage) -> ControlFlow<()>,
    stage: UpdateStage,
) -> Result<(), Error> {
    match on_progress(stage) {
        ControlFlow::Continue(()) => Ok(()),
        ControlFlow::Break(()) => Err(Error::Canceled),
    }
}

pub(crate) fn download(
    network: &Network,
    release: &Release,
    destination: &Path,
    on_progress: &mut impl FnMut(UpdateStage) -> ControlFlow<()>,
) -> Result<(), Error> {
    let expected = release.size;
    let mut received = 0;
    let mut report_progress = |received| {
        let total = expected;
        report_stage(on_progress, UpdateStage::Downloading { received, total })
    };
    report_progress(received)?;
    let mut reader = network.download(&release.url)?;
    let mut file = File::create_new(destination).map_err(Error::file(destination))?;
    let mut hasher = Hasher::new();
    let mut chunk = vec![0; CHUNK_SIZE];
    loop {
        let count = match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(count) => count,
            Err(_) => {
                return Err(Error::DownloadCutShort { received, expected });
            }
        };
        received += count as u64;
        if received > expected {
            return Err(Error::ResponseTooLarge { limit: expected });
        }
        hasher.update(&chunk[..count]);
        file.write_all(&chunk[..count])
            .map_err(Error::file(destination))?;
        report_progress(received)?;
    }
    if received < expected {
        Err(Error::DownloadCutShort { received, expected })
    } else if hasher.finalize() == release.fingerprint {
        Ok(())
    } else {
        Err(Error::TamperedPackage)
    }
}
