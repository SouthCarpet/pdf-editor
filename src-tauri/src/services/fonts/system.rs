//! The fonts that Windows has: the faces that DirectWrite lists, and the
//! font files that the registry names.

use std::path::PathBuf;

use anyhow::{ensure, Result};

use super::cache::{FontSource, ListedFace, RegisteredFont};
use crate::util::install_detect::{Hive, RegistryRead};

const FONTS_KEY: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Fonts";

pub struct WindowsFonts;

impl FontSource for WindowsFonts {
    fn registered(&self) -> Vec<RegisteredFont> {
        #[cfg(windows)]
        return registered_fonts(&crate::util::install_detect::WindowsRegistry, &fonts_dir());
        #[cfg(not(windows))]
        return Vec::new();
    }

    fn listed(&self) -> Result<Vec<ListedFace>> {
        #[cfg(windows)]
        let faces = directwrite::listed_faces()?;
        #[cfg(not(windows))]
        let faces: Vec<ListedFace> = Vec::new();
        ensure!(!faces.is_empty(), "Windows listed no font");
        Ok(faces)
    }
}

fn fonts_dir() -> PathBuf {
    let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    PathBuf::from(windows).join("Fonts")
}

/// The font files of the PC and of the user. The registry changes when a
/// font is installed or removed, so this list also tells if a cached list is
/// still true.
fn registered_fonts(
    registry: &impl RegistryRead,
    fonts_dir: &std::path::Path,
) -> Vec<RegisteredFont> {
    [Hive::LocalMachine, Hive::CurrentUser]
        .into_iter()
        .flat_map(|hive| {
            registry
                .value_names(hive, FONTS_KEY)
                .into_iter()
                .filter_map(move |name| {
                    let file = registry.string_value(hive, FONTS_KEY, &name)?;
                    // `join` keeps a full path as it is.
                    Some(RegisteredFont {
                        path: fonts_dir.join(file),
                        name,
                    })
                })
        })
        .collect()
}

#[cfg(windows)]
mod directwrite {
    use super::ListedFace;
    use anyhow::{Context, Result};
    use std::path::PathBuf;
    use windows::core::{Interface, HSTRING, PCWSTR};
    use windows::Win32::Foundation::BOOL;
    use windows::Win32::Globalization::GetUserDefaultLocaleName;
    use windows::Win32::Graphics::DirectWrite::{
        DWriteCreateFactory, IDWriteFactory, IDWriteFont, IDWriteFont3, IDWriteFontFamily,
        IDWriteLocalFontFileLoader, IDWriteLocalizedStrings, DWRITE_FACTORY_TYPE_SHARED,
        DWRITE_FONT_SIMULATIONS_NONE, DWRITE_INFORMATIONAL_STRING_POSTSCRIPT_NAME,
    };

    /// Every real face of every family. A face that Windows makes itself
    /// (a slanted or thickened copy) is not in a file, so it is left out. A
    /// family or face that Windows cannot read is left out too.
    pub fn listed_faces() -> Result<Vec<ListedFace>> {
        // SAFETY: plain COM calls; each out pointer is a local that outlives
        // its call, and `windows` releases the interfaces.
        unsafe {
            let factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let mut collection = None;
            // `true`: look again for fonts installed since the last call.
            factory.GetSystemFontCollection(&mut collection, true)?;
            let collection = collection.context("no font collection")?;
            Ok((0..collection.GetFontFamilyCount())
                .filter_map(|index| collection.GetFontFamily(index).ok())
                .filter_map(|family| faces_of(&family).ok())
                .flatten()
                .collect())
        }
    }

    unsafe fn faces_of(family: &IDWriteFontFamily) -> Result<Vec<ListedFace>> {
        let name = localized(&family.GetFamilyNames()?)?;
        Ok((0..family.GetFontCount())
            .filter_map(|index| family.GetFont(index).ok())
            .filter(|font| font.GetSimulations() == DWRITE_FONT_SIMULATIONS_NONE)
            .filter_map(|font| face_of(&name, &font).ok())
            .collect())
    }

    /// The reference gives the file and the number of the face, and does not
    /// open the font.
    unsafe fn face_of(family: &str, font: &IDWriteFont) -> Result<ListedFace> {
        let face = font.cast::<IDWriteFont3>()?.GetFontFaceReference()?;
        let file = face.GetFontFile()?;
        let loader: IDWriteLocalFontFileLoader = file.GetLoader()?.cast()?;
        let (mut key, mut key_size) = (std::ptr::null_mut(), 0);
        file.GetReferenceKey(&mut key, &mut key_size)?;
        let length = loader.GetFilePathLengthFromKey(key, key_size)?;
        let mut path = vec![0u16; length as usize + 1];
        loader.GetFilePathFromKey(key, key_size, &mut path)?;
        let path = String::from_utf16(&path[..length as usize])?;
        Ok(ListedFace {
            family: family.to_string(),
            system_name: system_name(font).unwrap_or_default(),
            path: PathBuf::from(path),
            index: face.GetFontFaceIndex(),
        })
    }

    unsafe fn system_name(font: &IDWriteFont) -> Result<String> {
        let (mut names, mut exists) = (None, BOOL::default());
        font.GetInformationalStrings(
            DWRITE_INFORMATIONAL_STRING_POSTSCRIPT_NAME,
            &mut names,
            &mut exists,
        )?;
        localized(&names.context("no PostScript name")?)
    }

    /// The name in the language of the user, else in English, else the first.
    unsafe fn localized(names: &IDWriteLocalizedStrings) -> Result<String> {
        let mut locale = [0u16; 85];
        GetUserDefaultLocaleName(&mut locale);
        let english = HSTRING::from("en-us");
        let index = [PCWSTR(locale.as_ptr()), PCWSTR(english.as_ptr())]
            .into_iter()
            .find_map(|locale| {
                let (mut index, mut exists) = (0, BOOL::default());
                names
                    .FindLocaleName(locale, &mut index, &mut exists)
                    .ok()
                    .filter(|()| exists.as_bool())
                    .map(|()| index)
            })
            .unwrap_or(0);
        let length = names.GetStringLength(index)? as usize;
        let mut name = vec![0u16; length + 1];
        names.GetString(index, &mut name)?;
        Ok(String::from_utf16(&name[..length])?)
    }
}
