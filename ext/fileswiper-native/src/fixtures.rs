use crate::model::{Capability, Item};

const DAY_MS: i64 = 86_400_000;
const BASE_MS: i64 = 1_775_001_600_000; // 2026-04-01T00:00:00Z

fn sample(
    id: &str,
    family: &str,
    name: &str,
    album_id: &str,
    album: &str,
    size: Option<u64>,
    timestamp_ms: i64,
) -> Item {
    let (taken_ms, modified_ms, added_ms) = match family {
        "photo" | "video" => (
            Some(timestamp_ms),
            Some(timestamp_ms + 60_000),
            Some(timestamp_ms + 120_000),
        ),
        _ => (None, Some(timestamp_ms), Some(timestamp_ms + 3_600_000)),
    };
    Item {
        id: id.to_string(),
        version: "v1".to_string(),
        name: name.to_string(),
        family: family.to_string(),
        album_id: album_id.to_string(),
        album: album.to_string(),
        size,
        taken_ms,
        modified_ms,
        added_ms,
        capability: if family == "document" {
            Capability::Permanent
        } else {
            Capability::Trash
        },
        protected: false,
    }
}

/// 20 accessible, unprotected samples: 8 photos, 5 videos, 4 audio, 3 documents.
pub fn tiny() -> Vec<Item> {
    let rows: [(&str, &str, &str, &str, &str, u64); 20] = [
        (
            "fake:photo:01",
            "photo",
            "Закат на озере.jpg",
            "album:vacation-2025",
            "Отпуск 2025",
            2_400_000,
        ),
        (
            "fake:photo:02",
            "photo",
            "Портрет у окна.jpg",
            "album:family",
            "Семья",
            1_850_000,
        ),
        (
            "fake:photo:03",
            "photo",
            "Прогулка по парку.jpg",
            "album:summer-2026",
            "Лето 2026",
            3_100_000,
        ),
        (
            "fake:photo:04",
            "photo",
            "Цветы в саду.jpg",
            "album:garden",
            "Сад",
            2_750_000,
        ),
        (
            "fake:photo:05",
            "photo",
            "Утренний туман.jpg",
            "album:summer-2026",
            "Лето 2026",
            4_200_000,
        ),
        (
            "fake:photo:06",
            "photo",
            "Старый мост.jpg",
            "album:travel",
            "Путешествия",
            3_600_000,
        ),
        (
            "fake:photo:07",
            "photo",
            "Закат на озере.jpg",
            "album:summer-2026",
            "Лето 2026",
            2_300_000,
        ),
        (
            "fake:photo:08",
            "photo",
            "Зимний лес.jpg",
            "album:winter",
            "Зима",
            3_900_000,
        ),
        (
            "fake:video:01",
            "video",
            "Первый снег.mp4",
            "album:camera",
            "Камера",
            48_000_000,
        ),
        (
            "fake:video:02",
            "video",
            "Морской прибой.mp4",
            "album:camera",
            "Камера",
            72_000_000,
        ),
        (
            "fake:video:03",
            "video",
            "Праздничный салют.mp4",
            "album:holidays",
            "Праздники",
            35_000_000,
        ),
        (
            "fake:video:04",
            "video",
            "Поездка в горы.mp4",
            "album:travel",
            "Путешествия",
            120_000_000,
        ),
        (
            "fake:video:05",
            "video",
            "Кот играет.mp4",
            "album:family",
            "Семья",
            18_000_000,
        ),
        (
            "fake:audio:01",
            "audio",
            "Тихий вечер.mp3",
            "album:music",
            "Музыка",
            5_600_000,
        ),
        (
            "fake:audio:02",
            "audio",
            "Летний дождь.flac",
            "album:music",
            "Музыка",
            31_000_000,
        ),
        (
            "fake:audio:03",
            "audio",
            "Любимая песня.m4a",
            "album:music",
            "Музыка",
            7_800_000,
        ),
        (
            "fake:audio:04",
            "audio",
            "Заметка голосом.wav",
            "album:recordings",
            "Мои записи",
            12_400_000,
        ),
        (
            "fake:document:01",
            "document",
            "Договор аренды.pdf",
            "album:work",
            "Работа",
            480_000,
        ),
        (
            "fake:document:02",
            "document",
            "Список покупок.txt",
            "album:personal",
            "Личное",
            12_000,
        ),
        (
            "fake:document:03",
            "document",
            "Резюме.docx",
            "album:work",
            "Работа",
            96_000,
        ),
    ];

    rows.iter()
        .enumerate()
        .map(|(index, &(id, family, name, album_id, album, size))| {
            let timestamp = BASE_MS - index as i64 * 3 * DAY_MS;
            sample(id, family, name, album_id, album, Some(size), timestamp)
        })
        .collect()
}

const SCALE_ALBUM_COUNT: usize = 250;
const SCALE_FAMILIES: [(&str, &str); 4] = [
    ("photo", "jpg"),
    ("video", "mp4"),
    ("audio", "mp3"),
    ("document", "pdf"),
];

/// Deterministic synthetic catalog of `n` rows across four families and 250 albums.
pub fn scale(n: usize) -> Vec<Item> {
    (0..n)
        .map(|index| {
            let (family, extension) = SCALE_FAMILIES[index % SCALE_FAMILIES.len()];
            let album_index = index % SCALE_ALBUM_COUNT;
            let size = match family {
                "photo" => 2_000_000 + (index as u64 % 500) * 20_000,
                "video" => 20_000_000 + (index as u64 % 200) * 150_000,
                "audio" => 3_000_000 + (index as u64 % 300) * 10_000,
                _ => 50_000 + (index as u64 % 400) * 1_000,
            };
            let timestamp = BASE_MS - (index as i64 % 360) * DAY_MS;
            sample(
                &format!("scale:{index:06}"),
                family,
                &format!("Файл {:06}.{extension}", index + 1),
                &format!("album:{album_index:03}"),
                &format!("Альбом {}", album_index + 1),
                if index % 13 == 0 { None } else { Some(size) },
                timestamp,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn tiny_has_expected_composition() {
        let items = tiny();
        assert_eq!(items.len(), 20);

        let families: Vec<&str> = items.iter().map(|item| item.family.as_str()).collect();
        assert!(families[..8].iter().all(|family| *family == "photo"));
        assert!(families[8..13].iter().all(|family| *family == "video"));
        assert!(families[13..17].iter().all(|family| *family == "audio"));
        assert!(families[17..].iter().all(|family| *family == "document"));

        assert!(
            items[..3]
                .iter()
                .all(|item| item.capability == Capability::Trash)
        );
        assert!(
            items
                .iter()
                .all(|item| !item.protected && item.capability != Capability::ViewOnly)
        );
        assert!(items.iter().all(|item| item.date_ms().is_some()));
        assert!(items.iter().all(|item| {
            item.name
                .chars()
                .any(|c| ('\u{0400}'..='\u{04FF}').contains(&c))
        }));

        let ids: HashSet<&str> = items.iter().map(|item| item.id.as_str()).collect();
        assert_eq!(ids.len(), items.len());
        let keys: HashSet<String> = items.iter().map(Item::key).collect();
        assert_eq!(keys.len(), items.len());

        assert_eq!(items, tiny());
    }

    #[test]
    fn tiny_has_duplicate_name_in_different_albums() {
        let items = tiny();
        let duplicates: Vec<&Item> = items
            .iter()
            .filter(|item| item.name == "Закат на озере.jpg")
            .collect();
        assert_eq!(duplicates.len(), 2);
        assert_ne!(duplicates[0].album_id, duplicates[1].album_id);
        assert_ne!(duplicates[0].key(), duplicates[1].key());
    }

    #[test]
    fn scale_is_deterministic_and_unique() {
        assert!(scale(0).is_empty());

        let items = scale(64);
        assert_eq!(items.len(), 64);
        assert_eq!(items, scale(64));
        assert!(items.iter().all(|item| item.date_ms().is_some()));
        assert!(items.iter().all(|item| !item.protected));

        assert_eq!(items[0].family, "photo");
        assert_eq!(items[1].family, "video");
        assert_eq!(items[2].family, "audio");
        assert_eq!(items[3].family, "document");

        let keys: HashSet<String> = items.iter().map(Item::key).collect();
        assert_eq!(keys.len(), items.len());

        let albums: HashSet<&str> = scale(250)
            .iter()
            .map(|item| item.album_id.as_str())
            .collect();
        assert_eq!(albums.len(), 250);
    }
}
