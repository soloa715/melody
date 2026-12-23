//! The graphics card for whisper.cpp: Vulkan on PCs, Metal on Macs with Apple's chips.
//!
//! Many PCs have no Vulkan (servers, virtual machines, missing drivers), and Windows
//! refuses to start a program that asks for a missing DLL. So Melody doesn't link to
//! Vulkan: the three functions whisper.cpp takes from it directly are defined here and
//! passed on to the driver's library when there is one.
//!
//! A broken driver can take the whole app down. A file says that the card is in use; if
//! it is still there at the next start, the card is left alone until the user asks again.

use serde::Serialize;
use std::ffi::CStr;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use whisper_rs::whisper_rs_sys as sys;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Gpu {
    /// As the driver calls it. None: there is none to use.
    pub name: Option<String>,
    /// Melody closed while using the card, so it isn't used for now.
    pub crashed: bool,
}

const BUSY: &str = "graphics-card-in-use";

/// The file that is there while the card is in use, once this run of Melody made it.
static MINE: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Keeps the file there while the card is in use.
pub struct InUse;

impl InUse {
    pub fn new(dir: &Path) -> std::io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        let file = dir.join(BUSY);
        std::fs::write(&file, "")?;
        *MINE.lock().unwrap() = Some(file);
        Ok(InUse)
    }
}

impl Drop for InUse {
    fn drop(&mut self) {
        done();
    }
}

/// The card is no longer in use, or the user closes Melody.
pub fn done() {
    if let Some(f) = MINE.lock().unwrap().take() {
        let _ = std::fs::remove_file(f);
    }
}

/// Whether an earlier run of Melody ended while it used the card.
fn crashed(dir: &Path) -> bool {
    MINE.lock().unwrap().is_none() && dir.join(BUSY).exists()
}

/// Forgets a crash, so that the card is tried again.
pub fn forgive(dir: &Path) {
    if crashed(dir) {
        let _ = std::fs::remove_file(dir.join(BUSY));
    }
}

/// The card to use, as whisper.cpp counts them, and its name.
struct Card {
    index: i32,
    name: String,
}

fn card() -> Option<&'static Card> {
    static CARD: OnceLock<Option<Card>> = OnceLock::new();
    CARD.get_or_init(|| {
        let mut cards: Vec<(bool, Card)> = Vec::new();
        // SAFETY: these only read whisper.cpp's list of devices, which it fills once and
        // keeps; the descriptions are C strings that live as long as the list.
        unsafe {
            for i in 0..sys::ggml_backend_dev_count() {
                let dev = sys::ggml_backend_dev_get(i);
                let kind = sys::ggml_backend_dev_type(dev);
                let own = kind == sys::ggml_backend_dev_type_GGML_BACKEND_DEVICE_TYPE_GPU;
                let shared = kind == sys::ggml_backend_dev_type_GGML_BACKEND_DEVICE_TYPE_IGPU;
                if !own && !shared {
                    continue;
                }
                let name = sys::ggml_backend_dev_description(dev);
                let name = if name.is_null() {
                    "Graphics card".into()
                } else {
                    CStr::from_ptr(name).to_string_lossy().trim().to_string()
                };
                let index = cards.len() as i32;
                cards.push((own, Card { index, name }));
            }
        }
        // Laptops list the weak built-in one first.
        let best = cards.iter().position(|(own, _)| *own).unwrap_or(0);
        (best < cards.len()).then(|| cards.swap_remove(best).1)
    })
    .as_ref()
}

/// The index of the card to use now, if any.
pub fn pick(dir: &Path) -> Option<i32> {
    if crashed(dir) {
        return None;
    }
    let _in_use = InUse::new(dir).ok()?;
    card().map(|c| c.index)
}

/// What Settings shows. Loads the driver, so not for the main thread.
pub fn info(dir: &Path) -> Gpu {
    let crashed = crashed(dir);
    if !crashed {
        pick(dir);
    }
    Gpu {
        name: (!crashed).then(card).flatten().map(|c| c.name.clone()),
        crashed,
    }
}

#[cfg(any(windows, target_os = "linux"))]
mod vulkan {
    use std::ffi::{c_char, c_void};
    use std::sync::OnceLock;

    type Any = *const c_void;
    type GetProc = unsafe extern "system" fn(Any, *const c_char) -> Any;
    type Features = unsafe extern "system" fn(Any, *mut c_void);
    type Copy = unsafe extern "system" fn(Any, Any, Any, u32, Any);

    struct Driver {
        get_proc: GetProc,
        features: Features,
        copy: Copy,
        /// Keeps the functions above loaded.
        _lib: libloading::Library,
    }

    fn driver() -> Option<&'static Driver> {
        static DRIVER: OnceLock<Option<Driver>> = OnceLock::new();
        DRIVER
            .get_or_init(|| {
                // SAFETY: the system's own Vulkan loader, with the types its headers give.
                unsafe {
                    #[cfg(windows)]
                    let lib: libloading::Library =
                        libloading::os::windows::Library::load_with_flags(
                            "vulkan-1.dll",
                            libloading::os::windows::LOAD_LIBRARY_SEARCH_SYSTEM32,
                        )
                        .ok()?
                        .into();
                    #[cfg(not(windows))]
                    let lib = libloading::Library::new("libvulkan.so.1").ok()?;
                    Some(Driver {
                        get_proc: *lib.get(b"vkGetInstanceProcAddr\0").ok()?,
                        features: *lib.get(b"vkGetPhysicalDeviceFeatures2\0").ok()?,
                        copy: *lib.get(b"vkCmdCopyBuffer\0").ok()?,
                        _lib: lib,
                    })
                }
            })
            .as_ref()
    }

    /// Stands for every Vulkan function when there is no driver. whisper.cpp asks for
    /// the version first, takes this answer as an error and goes on without Vulkan.
    extern "system" fn missing() -> i32 {
        const VK_ERROR_INITIALIZATION_FAILED: i32 = -3;
        VK_ERROR_INITIALIZATION_FAILED
    }

    #[no_mangle]
    unsafe extern "system" fn vkGetInstanceProcAddr(instance: Any, name: *const c_char) -> Any {
        match driver() {
            Some(d) => (d.get_proc)(instance, name),
            None => missing as extern "system" fn() -> i32 as Any,
        }
    }

    #[no_mangle]
    unsafe extern "system" fn vkGetPhysicalDeviceFeatures2(device: Any, features: *mut c_void) {
        if let Some(d) = driver() {
            (d.features)(device, features)
        }
    }

    #[no_mangle]
    unsafe extern "system" fn vkCmdCopyBuffer(cmd: Any, from: Any, to: Any, n: u32, what: Any) {
        if let Some(d) = driver() {
            (d.copy)(cmd, from, to, n, what)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_is_remembered_until_forgiven() {
        let dir = std::env::temp_dir().join(format!("melody-gpu-{}", std::process::id()));
        let dir = dir.as_path();
        {
            let _in_use = InUse::new(dir).unwrap();
            assert!(dir.join(BUSY).exists());
            assert!(!crashed(dir));
        }
        assert!(!dir.join(BUSY).exists());
        // Left by a run of Melody that didn't get to clean up.
        std::fs::write(dir.join(BUSY), "").unwrap();
        assert!(crashed(dir));
        assert_eq!(pick(dir), None);
        assert!(info(dir).crashed);
        forgive(dir);
        assert!(!crashed(dir));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
