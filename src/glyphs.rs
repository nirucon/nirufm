//! Nirufont icons for the sidebar and the small views (list and compact).
//!
//! With Nirufont installed and the NIRUX icons (`icons = "nirux"`, the
//! default), places and the rows of the list and compact views draw a
//! Nirufont icon in the text's colours: the same line icons as the bar and
//! the launcher, sharp at any scale. The icon and thumbnail views keep the
//! larger niruicons art and the thumbnails. Without Nirufont (or with
//! `icons = "theme"`) every view draws the pictures as before.
use nirukit::icons as nf;

/// The Nirufont icon for a freedesktop icon name of a place or folder
/// (`user-home`, `folder-download`, `drive-removable-media`, ...).
pub fn for_icon_name(name: &str) -> Option<char> {
    Some(match name {
        "user-home" => nf::FOLDER_HOME,
        "user-desktop" => nf::FOLDER_DESKTOP,
        "folder-documents" => nf::FOLDER_DOCUMENTS,
        "folder-download" => nf::FOLDER_DOWNLOADS,
        "folder-music" => nf::FOLDER_MUSIC,
        "folder-pictures" => nf::FOLDER_PICTURES,
        "folder-videos" => nf::FOLDER_VIDEOS,
        "folder-templates" => nf::FOLDER_TEMPLATES,
        "folder-publicshare" => nf::FOLDER_PUBLIC,
        "folder-nextcloud" => nf::FOLDER_NEXTCLOUD,
        "folder-git" => nf::FOLDER_GIT,
        "folder-remote" => nf::FOLDER_REMOTE,
        "folder" => nf::FOLDER,
        "user-trash" => nf::TRASH,
        "user-trash-full" => nf::TRASH_FULL,
        "document-open-recent" => nf::RECENT,
        "drive-harddisk" => nf::DRIVE_HARDDISK,
        "drive-removable-media" | "drive-removable-media-usb" | "media-flash" => {
            nf::DRIVE_REMOVABLE
        }
        "network-server" => nf::HOST_SERVER,
        "network-workgroup" => nf::NETWORK,
        _ => return None,
    })
}

/// The Nirufont icon for a file of type `mime`; `executable` marks a file
/// with the execute bit whose type is not known.
pub fn for_mime(mime: &str, executable: bool) -> char {
    let (top, sub) = mime.split_once('/').unwrap_or((mime, ""));
    let has = |words: &[&str]| words.iter().any(|w| sub.contains(w));
    match top {
        "image" => return nf::FILE_IMAGE,
        "video" => return nf::FILE_VIDEO,
        "audio" => return nf::FILE_AUDIO,
        "font" => return nf::FILE_FONT,
        _ => {}
    }
    match mime {
        "application/pdf" => return nf::FILE_PDF,
        "text/markdown" | "text/x-markdown" => return nf::FILE_MARKDOWN,
        "text/html" | "application/xhtml+xml" => return nf::FILE_HTML,
        "text/calendar" => return nf::FILE_CALENDAR,
        "text/csv" => return nf::FILE_SHEET,
        "application/rtf" | "text/rtf" | "application/msword" => return nf::FILE_DOC,
        "application/octet-stream" if executable => return nf::FILE_EXEC,
        "application/octet-stream" => return nf::FILE_UNKNOWN,
        _ => {}
    }
    if has(&["spreadsheet", "ms-excel"]) {
        nf::FILE_SHEET
    } else if has(&["presentation", "powerpoint"]) {
        nf::FILE_SLIDES
    } else if has(&["opendocument.text", "wordprocessing"]) {
        nf::FILE_DOC
    } else if has(&["sqlite", "x-database"]) {
        nf::FILE_DB
    } else if sub.ends_with(".iso") || has(&["iso9660", "cd-image", "disk-image", "x-raw-disk"]) {
        nf::FILE_DISC
    } else if has(&[
        "zip",
        "tar",
        "gzip",
        "bzip",
        "x-xz",
        "zstd",
        "7z",
        "rar",
        "lzma",
        "archive",
        "x-deb",
        "x-rpm",
        "compressed",
    ]) {
        nf::FILE_ARCHIVE
    } else if has(&["executable", "sharedlib", "x-object"]) {
        nf::FILE_EXEC
    } else if has(&["pgp", "x-pem", "pkcs", "x-x509", "x-ssh-key"]) {
        nf::FILE_KEY
    } else if has(&["toml", "yaml", "x-ini", "x-desktop", "x-config"]) {
        nf::FILE_CONFIG
    } else if (top == "text" && sub.starts_with("x-"))
        || has(&[
            "javascript",
            "json",
            "xml",
            "shellscript",
            "x-perl",
            "x-python",
            "x-ruby",
        ])
    {
        nf::FILE_CODE
    } else if top == "text" {
        nf::FILE_TEXT
    } else if executable {
        nf::FILE_EXEC
    } else {
        nf::FILE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_have_their_icons() {
        assert_eq!(for_icon_name("user-home"), Some(nf::FOLDER_HOME));
        assert_eq!(for_icon_name("folder-download"), Some(nf::FOLDER_DOWNLOADS));
        assert_eq!(
            for_icon_name("folder-nextcloud"),
            Some(nf::FOLDER_NEXTCLOUD)
        );
        assert_eq!(for_icon_name("user-trash-full"), Some(nf::TRASH_FULL));
        assert_eq!(for_icon_name("media-flash"), Some(nf::DRIVE_REMOVABLE));
        assert_eq!(for_icon_name("document-open-recent"), Some(nf::RECENT));
        assert_eq!(for_icon_name("emblem-symbolic-link"), None);
    }

    #[test]
    fn file_types_have_their_icons() {
        assert_eq!(for_mime("image/png", false), nf::FILE_IMAGE);
        assert_eq!(for_mime("video/mp4", false), nf::FILE_VIDEO);
        assert_eq!(for_mime("audio/flac", false), nf::FILE_AUDIO);
        assert_eq!(for_mime("application/pdf", false), nf::FILE_PDF);
        assert_eq!(
            for_mime("application/x-compressed-tar", false),
            nf::FILE_ARCHIVE
        );
        assert_eq!(for_mime("application/zip", false), nf::FILE_ARCHIVE);
        assert_eq!(for_mime("text/x-python", false), nf::FILE_CODE);
        assert_eq!(for_mime("application/json", false), nf::FILE_CODE);
        assert_eq!(for_mime("text/plain", false), nf::FILE_TEXT);
        assert_eq!(for_mime("text/markdown", false), nf::FILE_MARKDOWN);
        assert_eq!(
            for_mime("application/vnd.oasis.opendocument.spreadsheet", false),
            nf::FILE_SHEET
        );
        assert_eq!(
            for_mime(
                "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
                false
            ),
            nf::FILE_DOC
        );
        assert_eq!(
            for_mime("application/x-iso9660-image", false),
            nf::FILE_DISC
        );
        assert_eq!(for_mime("application/vnd.efi.iso", false), nf::FILE_DISC);
        assert_eq!(for_mime("application/toml", false), nf::FILE_CONFIG);
        assert_eq!(for_mime("application/octet-stream", true), nf::FILE_EXEC);
        assert_eq!(
            for_mime("application/octet-stream", false),
            nf::FILE_UNKNOWN
        );
        assert_eq!(for_mime("application/x-something", false), nf::FILE);
    }

    #[test]
    fn every_icon_used_is_a_nirufont_icon() {
        for name in [
            "user-home",
            "user-desktop",
            "folder-documents",
            "folder-download",
            "folder-music",
            "folder-pictures",
            "folder-videos",
            "folder-git",
            "user-trash",
            "drive-harddisk",
            "network-server",
            "network-workgroup",
        ] {
            assert!(nf::is_icon(for_icon_name(name).unwrap()), "{name}");
        }
    }
}
