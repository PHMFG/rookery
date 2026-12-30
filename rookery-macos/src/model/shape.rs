use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::Arc;

use block2::RcBlock;
use objc2_metal::{MTLBuffer, MTLDevice, MTLResourceOptions, MTLTexture};

use super::gpu::{Gpu, Object, missing};
use super::texture::{self, Opacity};
use super::{ModelMesh, ModelPart};
use crate::Failure;
use crate::block::{Block, Plain};

pub(super) struct Shape {
    pub vertices: Object<dyn MTLBuffer>,
    pub triangles: Object<dyn MTLBuffer>,
    pub parts: Vec<(ModelPart, Object<dyn MTLTexture>)>,
}

impl Shape {
    pub fn new(gpu: &Gpu, mesh: &ModelMesh, wanted: &dyn Fn() -> bool) -> Result<Self, Failure> {
        let last = mesh.triangles.iter().flatten().max();
        let vertices = mesh.vertices.len();
        let fits = |part: &ModelPart| {
            part.triangles.start <= part.triangles.end && part.triangles.end <= mesh.triangles.len()
        };
        if last.is_none_or(|last| *last as usize >= vertices) || !mesh.parts.iter().all(fits) {
            return Err(Failure::NotDrawable(
                "a triangle points outside the model".to_owned(),
            ));
        }
        let still_wanted = || {
            let given_up = || Failure::NotDrawable("it was given up".to_owned());
            wanted().then_some(()).ok_or_else(given_up)
        };
        still_wanted()?;
        let white = texture::white(gpu).ok_or_else(|| missing("a texture"))?;
        let textures: BTreeSet<_> = mesh.parts.iter().filter_map(texture_of).collect();
        let side = texture::largest_side(textures.len());
        let mut opened = BTreeMap::<_, Option<Object<dyn MTLTexture>>>::new();
        let mut parts = Vec::with_capacity(mesh.parts.len());
        for part in &mesh.parts {
            let texture = match texture_of(part) {
                None => None,
                Some((number, opacity)) => match opened.entry((number, opacity)) {
                    Entry::Occupied(known) => known.into_mut().as_ref(),
                    Entry::Vacant(place) => {
                        still_wanted()?;
                        let data = mesh.textures.get(number).copied().flatten();
                        let read = |data| texture::read(gpu, data, opacity, side);
                        place.insert(data.and_then(read)).as_ref()
                    }
                },
            };
            parts.push((part.clone(), texture.unwrap_or(&white).clone()));
        }
        Ok(Self {
            vertices: share(gpu, &mesh.vertices)?,
            triangles: share(gpu, &mesh.triangles)?,
            parts,
        })
    }
}

fn texture_of(part: &ModelPart) -> Option<(usize, Opacity)> {
    let opacity = part.hole_below.map_or(Opacity::Ignored, |_| Opacity::Kept);
    Some((part.texture?, opacity))
}

#[expect(
    unsafe_code,
    reason = "the pages are whole, nobody writes to a shared block, and the buffer keeps it alive until the graphics card lets go"
)]
fn share<T: Plain>(gpu: &Gpu, block: &Arc<Block<T>>) -> Result<Object<dyn MTLBuffer>, Failure> {
    let (start, bytes) = block.pages();
    let owner = Arc::clone(block);
    let let_go = RcBlock::new(move |_: NonNull<c_void>, _: usize| {
        let _alive_until_here = &owner;
    });
    unsafe {
        gpu.device
            .newBufferWithBytesNoCopy_length_options_deallocator(
                start,
                bytes,
                MTLResourceOptions::StorageModeShared,
                Some(&let_go),
            )
    }
    .ok_or_else(|| missing("memory for the model"))
}
