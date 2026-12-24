//! What a paste on a Mac brings that gpui's clipboard leaves behind: an
//! image with a text beside it, of which gpui tells the text alone, and a
//! TIFF, which screenshot tools and Preview copy and the yard draws nowhere.
//! An image goes to the draft as a PNG or a JPEG.
//!
//! The rules are plain functions; the pasteboard and the conversion are
//! AppKit's, on a Mac alone.

use crate::{draft, model};

/// The kinds of image data that are asked for, the one to have first: a
/// screenshot is there as a PNG, and as a TIFF the system makes of it.
const KINDS: [&str; 3] = ["public.png", "public.jpeg", "public.tiff"];

/// The image among what is copied, whatever text is beside it. `data` is
/// what the pasteboard has of a kind.
fn image_of(data: impl Fn(&str) -> Option<Vec<u8>>) -> Option<Vec<u8>> {
    KINDS.into_iter().find_map(data)
}

fn is_tiff(bytes: &[u8]) -> bool {
    bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*")
}

/// The image `bytes` as it is attached, held to the yard's cap where that is
/// known: a TIFF as what `to_png` makes of it. None where they are no image.
fn image_found(
    bytes: Vec<u8>,
    cap: Option<u64>,
    to_png: impl Fn(&[u8]) -> Option<Vec<u8>>,
) -> Option<draft::Found> {
    let bytes = match model::image_type(&bytes) {
        Some(_) => bytes,
        None if is_tiff(&bytes) => to_png(&bytes)?,
        None => return None,
    };
    let mut found = draft::pasted(bytes);
    found.refused = over(&found.bytes, cap);
    Some(found)
}

/// A file that was copied, as it is attached: a TIFF as the PNG `to_png`
/// makes of it, under a PNG's name, and any other, one that is refused or one
/// that cannot be converted, as it came.
fn file_found(
    found: draft::Found,
    cap: Option<u64>,
    to_png: impl Fn(&[u8]) -> Option<Vec<u8>>,
) -> draft::Found {
    if found.refused.is_some() || !is_tiff(&found.bytes) {
        return found;
    }
    let (stem, _) = draft::split_name(&found.name);
    let Ok(name) = draft::fit_name(stem, "", ".png") else {
        return found;
    };
    let Some(png) = to_png(&found.bytes) else {
        return found;
    };
    draft::Found {
        name,
        size: png.len() as u64,
        refused: over(&png, cap),
        bytes: png,
    }
}

fn over(bytes: &[u8], cap: Option<u64>) -> Option<String> {
    cap.and_then(|cap| model::over_cap_for(bytes, bytes.len(), cap))
}

#[cfg(target_os = "macos")]
mod mac {
    use objc2::rc::autoreleasepool;
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSPasteboard};
    use objc2_foundation::{NSData, NSDictionary, NSString};

    use crate::draft::Found;

    /// The image on the system's pasteboard. Not in a test, which leaves the
    /// person's own alone.
    #[cfg(not(test))]
    pub fn image() -> Option<Vec<u8>> {
        image_on(&NSPasteboard::generalPasteboard())
    }

    pub(super) fn image_on(board: &NSPasteboard) -> Option<Vec<u8>> {
        autoreleasepool(|_| {
            super::image_of(|kind| {
                let data = board.dataForType(&NSString::from_str(kind))?;
                Some(data.to_vec())
            })
        })
    }

    /// An image of the pasteboard as it is attached. It may take a while, so
    /// not on the window's thread.
    pub fn pasted(bytes: Vec<u8>, cap: Option<u64>) -> Option<Found> {
        super::image_found(bytes, cap, png_of)
    }

    /// A file that was copied in the Finder as it is attached, as above.
    pub fn file(found: Found, cap: Option<u64>) -> Found {
        super::file_found(found, cap, png_of)
    }

    fn png_of(tiff: &[u8]) -> Option<Vec<u8>> {
        converted(tiff, NSBitmapImageFileType::PNG)
    }

    /// AppKit's conversion, which needs no codec of footplate's own.
    pub(super) fn converted(bytes: &[u8], to: NSBitmapImageFileType) -> Option<Vec<u8>> {
        autoreleasepool(|_| {
            let bitmap = NSBitmapImageRep::imageRepWithData(&NSData::with_bytes(bytes))?;
            // SAFETY: an empty dictionary has no value of a wrong type.
            let image =
                unsafe { bitmap.representationUsingType_properties(to, &NSDictionary::new()) }?;
            Some(image.to_vec())
        })
    }
}

#[cfg(target_os = "macos")]
pub use mac::file;
#[cfg(all(target_os = "macos", not(test)))]
pub use mac::{image, pasted};

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = include_bytes!("fixtures/shot-page.png");
    const TIFF: &[u8] = b"II*\0 and the rest";

    fn to_png(_: &[u8]) -> Option<Vec<u8>> {
        Some(PNG.to_vec())
    }

    #[test]
    fn a_png_is_taken_before_the_tiff_made_of_it() {
        let has = |kinds: &'static [&str]| {
            image_of(move |kind| kinds.contains(&kind).then(|| kind.as_bytes().to_vec()))
        };
        assert_eq!(
            has(&["public.tiff", "public.png"]).as_deref(),
            Some(&b"public.png"[..])
        );
        assert_eq!(
            has(&["public.utf8-plain-text", "public.tiff"]).as_deref(),
            Some(&b"public.tiff"[..])
        );
        assert_eq!(has(&["public.utf8-plain-text", "public.file-url"]), None);
    }

    #[test]
    fn a_tiff_is_attached_as_a_png_and_what_is_no_image_not_at_all() {
        for tiff in [TIFF, b"MM\0* and the rest"] {
            let found = image_found(tiff.to_vec(), None, to_png).unwrap();
            assert_eq!(found, draft::pasted(PNG.to_vec()));
        }
        let kept = image_found(PNG.to_vec(), None, |_| panic!("a PNG stays as it is"));
        assert_eq!(kept, Some(draft::pasted(PNG.to_vec())));
        assert_eq!(image_found(b"some text".to_vec(), None, to_png), None);
        assert_eq!(image_found(TIFF.to_vec(), None, |_| None), None);
    }

    #[test]
    fn a_pasted_image_is_held_to_the_cap_where_it_is_known() {
        let found = image_found(TIFF.to_vec(), Some(1), to_png).unwrap();
        assert!(found.refused.unwrap().contains("at most"));
        // A yard that did not say its cap is asked again as the mail goes.
        let mut png = PNG.to_vec();
        png.resize(crate::api::BLOB_MAX_BYTES as usize + 1, 0);
        let found = image_found(png.clone(), None, to_png).unwrap();
        assert_eq!(found.refused, None);
        assert_eq!(found.bytes, png);
    }

    #[test]
    fn a_copied_tiff_file_becomes_a_png_and_other_files_stay() {
        let dir = tempfile::tempdir().unwrap();
        let copied = |name: &str, bytes: &[u8], cap| {
            let path = dir.path().join(name);
            std::fs::write(&path, bytes).unwrap();
            draft::dropped(&path, cap, u64::MAX, 0).pop().unwrap()
        };
        let tiff = copied("a scan #1.tiff", TIFF, None);
        let found = file_found(tiff.clone(), None, to_png);
        assert_eq!(found.name, "a scan #1.png");
        assert_eq!((found.bytes.as_slice(), found.refused), (PNG, None));
        assert_eq!(found.size, PNG.len() as u64);
        // The PNG is what the yard's cap holds.
        let over = file_found(tiff.clone(), Some(TIFF.len() as u64), to_png);
        assert!(over.refused.unwrap().contains("at most"));
        // One that will not convert is a file as any other.
        assert_eq!(file_found(tiff.clone(), None, |_| None), tiff);
        let never = |_: &[u8]| panic!("converted");
        for found in [
            copied("a screenshot #1.png", PNG, None),
            copied("notes.txt", b"This is a text file", None),
            // Refused by its size, which is not read past its first bytes.
            copied("large.tiff", TIFF, Some(1)),
        ] {
            assert_eq!(file_found(found.clone(), None, never), found);
        }
        assert!(copied("large.png", PNG, Some(1)).bytes.is_empty());
    }

    #[cfg(target_os = "macos")]
    mod on_a_mac {
        use objc2::rc::Retained;
        use objc2_app_kit::{NSBitmapImageFileType, NSPasteboard};
        use objc2_foundation::{NSArray, NSData, NSString};

        use super::super::mac::{converted, image_on, pasted};
        use super::PNG;

        const TEXT: &str = "public.utf8-plain-text";

        /// A pasteboard of the test's own with `bytes` as `kind`, and a text
        /// beside it.
        fn board(kind: &str, bytes: &[u8]) -> Retained<NSPasteboard> {
            let board = NSPasteboard::pasteboardWithUniqueName();
            let (kind, text) = (NSString::from_str(kind), NSString::from_str(TEXT));
            // SAFETY: no owner, since all the data is given at once.
            unsafe {
                board.declareTypes_owner(&NSArray::from_slice(&[&*kind, &*text]), None);
            }
            assert!(board.setString_forType(&NSString::from_str("screenshot"), &text));
            assert!(board.setData_forType(Some(&NSData::with_bytes(bytes)), &kind));
            board
        }

        #[test]
        fn screenshots_are_images_even_with_a_text_alternative() {
            let board = board("public.png", PNG);
            assert_eq!(image_on(&board).as_deref(), Some(PNG));
            board.clearContents();
        }

        #[test]
        fn a_tiff_screenshot_becomes_a_png() {
            let tiff = converted(PNG, NSBitmapImageFileType::TIFF).unwrap();
            let board = board("public.tiff", &tiff);
            let found = pasted(image_on(&board).unwrap(), None).unwrap();
            assert_eq!(crate::model::image_type(&found.bytes), Some("image/png"));
            let of = |bytes: &[u8]| image::load_from_memory(bytes).unwrap().to_rgba8();
            assert_eq!(of(&found.bytes), of(PNG));
            board.clearContents();
            assert_eq!(pasted(b"II*\0broken".to_vec(), None), None);
        }

        #[test]
        fn text_alone_is_left_to_gpui() {
            let board = board(TEXT, b"/tmp/a.png");
            assert_eq!(image_on(&board), None);
            board.clearContents();
        }
    }
}
