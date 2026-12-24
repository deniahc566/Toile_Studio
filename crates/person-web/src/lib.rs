//! The fit of the person to a body (v2 ticket 22), for the app's avatar worker. It is a wasm
//! module of its own, so that the first load of the app does not carry it: the app loads it with
//! the person's files. It has no imports and no JavaScript glue: the worker writes the files into
//! its memory and reads the result from it (app/src/person/fit.ts).

use toile_avatar::person_mesh::{self, PersonMesh};

/// Room for `len` bytes that the caller writes. Never freed: the worker stops after one fit.
#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    Box::leak(vec![0u8; len].into_boxed_slice()).as_mut_ptr()
}

/// Carries a cut-out texture's color into its transparent pixels ([`person_mesh::bleed`]), in
/// place; `width`: pixels a row.
///
/// # Safety
///
/// `rgba` and `length` are a buffer that [`alloc`] gave and that the caller filled.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bleed(rgba: *mut u8, length: usize, width: usize) {
    // SAFETY: see above.
    let rgba = unsafe { std::slice::from_raw_parts_mut(rgba, length) };
    person_mesh::bleed(width, rgba);
}

/// The person of the file `person` (a `.person`) with the hair of `hair` (a `.hair`), fitted to
/// the mannequin of `shape` (the bytes of `avatarShape` or `defaultAvatarShape`). The result is
/// two words and then bytes: 1, the length and the bytes of `ViewportCanvas.setPerson`; or 0,
/// the length and an error's text (a file that cannot be read or is of the other kind).
///
/// # Safety
///
/// Each pointer and length is a buffer that [`alloc`] gave and that the caller filled.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fit_person(
    person: *const u8,
    person_len: usize,
    hair: *const u8,
    hair_len: usize,
    shape: *const u8,
    shape_len: usize,
) -> *const u8 {
    // SAFETY: see above.
    let (person, hair, shape) = unsafe {
        (
            std::slice::from_raw_parts(person, person_len),
            std::slice::from_raw_parts(hair, hair_len),
            std::slice::from_raw_parts(shape, shape_len),
        )
    };
    let (ok, bytes) = match PersonMesh::fit(person, hair, shape) {
        Ok(mesh) => (1u32, mesh.to_bytes()),
        Err(error) => (0, error.into_bytes()),
    };
    let mut reply = Vec::with_capacity(8 + bytes.len());
    reply.extend(ok.to_le_bytes());
    reply.extend((bytes.len() as u32).to_le_bytes());
    reply.extend(bytes);
    reply.leak().as_ptr()
}
