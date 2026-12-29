//! Document IDs for Android's external storage provider. Never construct a
//! URI by concatenating path text, or interpret another provider's opaque IDs.
fn directory(volume: &str, path: &str) -> Option<String> {
    if volume.is_empty()
        || !volume
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
        || path.contains(['\\', ':'])
        || path.chars().any(char::is_control)
        || (!path.is_empty() && path.split('/').any(|s| matches!(s, "" | "." | "..")))
    {
        return None;
    }
    Some(format!("{volume}:{path}"))
}

fn parent(path: &str) -> Option<&str> {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    (!path.starts_with('/') && !matches!(name, "" | "." | "..")).then_some(folder)
}

pub fn document_parent(id: &str) -> Option<String> {
    let (volume, file) = id.split_once(':')?;
    directory(volume, parent(file)?)
}

pub fn media_parent(sdk: i32, location: &str, volume: Option<&str>) -> Option<String> {
    if sdk >= 29 {
        let relative = location.strip_suffix('/').unwrap_or(location);
        return match volume? {
            "external_primary" => directory("primary", relative),
            "external" | "internal" => None,
            uuid => directory(&uuid.to_ascii_uppercase(), relative),
        };
    }
    let (root, file) = location.strip_prefix("/storage/")?.split_once('/')?;
    if root == "emulated" {
        let (user, file) = file.split_once('/')?;
        user.parse::<u32>().ok()?;
        directory("primary", parent(file)?)
    } else {
        directory(root, parent(file)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_entire_parent_and_leaves_uri_encoding_to_android() {
        assert_eq!(
            media_parent(36, "DCIM/Май #2/", Some("external_primary")).as_deref(),
            Some("primary:DCIM/Май #2")
        );
        assert_eq!(
            media_parent(29, "Music/", Some("6f31-abcd")).as_deref(),
            Some("6F31-ABCD:Music")
        );
        assert_eq!(
            document_parent("primary:Books/Old/a.pdf").as_deref(),
            Some("primary:Books/Old")
        );
        assert_eq!(
            document_parent("primary:a.txt").as_deref(),
            Some("primary:")
        );
    }

    #[test]
    fn old_media_paths_include_the_file_name() {
        assert_eq!(
            media_parent(28, "/storage/emulated/10/DCIM/p.jpg", None).as_deref(),
            Some("primary:DCIM")
        );
        assert_eq!(
            media_parent(26, "/storage/ABCD-1234/song.mp3", None).as_deref(),
            Some("ABCD-1234:")
        );
    }

    #[test]
    fn rejects_ambiguous_or_malformed_locations() {
        for id in [
            "12345",
            "primary:../foo",
            "primary:/etc/a",
            ":file",
            "primary:x//y/z",
            "primary:x/",
        ] {
            assert_eq!(document_parent(id), None);
        }
        assert_eq!(media_parent(33, "DCIM/", Some("external")), None);
        assert_eq!(media_parent(30, "DCIM/", None), None);
        assert_eq!(media_parent(28, "/data/private/img.jpg", None), None);
    }
}
