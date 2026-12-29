use std::cmp::{Ordering, Reverse};

use chrono::{Datelike, FixedOffset, TimeZone, Utc};
use chrono_tz::Tz;
use rand::Rng;
use rand::SeedableRng;
use rand::rngs::SmallRng;

use crate::model::Item;

const DIGIT_SORT_RANK: u32 = 500;
const MIN_PLAUSIBLE_YEAR: i32 = 1970;
const MAX_PLAUSIBLE_YEAR: i32 = 2100;

/// Returns the calendar month of an item in the requested local zone.
///
/// The zone may be an IANA name such as `Europe/Berlin`, a fixed UTC offset
/// such as `+03:00` or `-0530`, or `UTC`. Timestamps that are missing or
/// implausible, and unrecognised zones, produce `unknown`.
pub fn month(item: &Item, zone: &str) -> String {
    let Some(ms) = trusted_date_ms(item) else {
        return "unknown".to_string();
    };
    let Some(utc) = Utc.timestamp_millis_opt(ms).single() else {
        return "unknown".to_string();
    };

    let zone = zone.trim();
    let (year, month) = if let Some(offset) = parse_fixed_zone(zone) {
        let local = utc.with_timezone(&offset);
        (local.year(), local.month())
    } else if let Ok(tz) = zone.parse::<Tz>() {
        let local = utc.with_timezone(&tz);
        (local.year(), local.month())
    } else {
        return "unknown".to_string();
    };

    format!("{:04}-{:02}", year, month)
}

/// Orders the prefix of `items` needed for a deck of at most `limit` cards.
///
/// `sort` is one of `shuffle`, `newest`, `oldest`, `largest`, `smallest`,
/// `name` or `reverseName`. The caller truncates the slice afterwards.
/// Unknown modes fall back to natural name order.
pub fn order(items: &mut [Item], sort: &str, seed: u64, limit: usize) {
    let len = items.len();
    let take = limit.min(len);
    if take == 0 {
        return;
    }

    if sort == "shuffle" {
        let mut rng = SmallRng::seed_from_u64(seed);
        // Partial Fisher-Yates: positions 0..take form a uniformly sampled
        // ordered subset without replacement. The prefix matches a full
        // shuffle with the same seed.
        for i in 0..take {
            if i + 1 < len {
                let j = rng.random_range(i..len);
                items.swap(i, j);
            }
        }
        return;
    }

    match sort {
        "newest" => {
            items.sort_by_cached_key(|item| {
                let date = trusted_date_ms(item);
                (
                    date.is_none(),
                    Reverse(date.unwrap_or(i64::MIN)),
                    item.key(),
                )
            });
        }
        "oldest" => {
            items.sort_by_cached_key(|item| {
                let date = trusted_date_ms(item);
                (date.is_none(), date.unwrap_or(i64::MAX), item.key())
            });
        }
        "largest" => {
            items.sort_by_cached_key(|item| {
                let size = item.size;
                (size.is_none(), Reverse(size.unwrap_or(0)), item.key())
            });
        }
        "smallest" => {
            items.sort_by_cached_key(|item| {
                let size = item.size;
                (size.is_none(), size.unwrap_or(u64::MAX), item.key())
            });
        }
        "reverseName" => {
            items.sort_by_cached_key(|item| (Reverse(NaturalKey::new(&item.name)), item.key()));
        }
        _ => {
            items.sort_by_cached_key(|item| (NaturalKey::new(&item.name), item.key()));
        }
    }
}

fn trusted_date_ms(item: &Item) -> Option<i64> {
    item.date_ms().filter(|&ms| plausible_date_ms(ms))
}

fn plausible_date_ms(ms: i64) -> bool {
    if ms <= 0 {
        return false;
    }
    let Some(dt) = Utc.timestamp_millis_opt(ms).single() else {
        return false;
    };
    (MIN_PLAUSIBLE_YEAR..=MAX_PLAUSIBLE_YEAR).contains(&dt.year())
}

fn parse_fixed_zone(zone: &str) -> Option<FixedOffset> {
    if zone.is_empty() {
        return None;
    }
    if zone.eq_ignore_ascii_case("utc") || zone.eq_ignore_ascii_case("z") {
        return FixedOffset::east_opt(0);
    }

    let bytes = zone.as_bytes();
    let sign: i32 = match bytes[0] {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let rest = &zone[1..];
    let (hour_part, minute_part) = if let Some((h, m)) = rest.split_once(':') {
        if m.contains(':') {
            return None;
        }
        (h, m)
    } else if rest.len() == 2 {
        (rest, "00")
    } else if rest.len() == 4 && rest.is_ascii() {
        (&rest[..2], &rest[2..])
    } else {
        return None;
    };

    if hour_part.is_empty() || hour_part.len() > 2 || minute_part.len() != 2 {
        return None;
    }
    if !hour_part.bytes().all(|b| b.is_ascii_digit())
        || !minute_part.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let hours: i32 = hour_part.parse().ok()?;
    let minutes: i32 = minute_part.parse().ok()?;
    if hours > 23 || minutes > 59 {
        return None;
    }
    let total = hours * 3600 + minutes * 60;
    FixedOffset::east_opt(sign * total)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum NatUnit {
    Number(Vec<u8>),
    Char(u32),
}

impl Ord for NatUnit {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (NatUnit::Number(a), NatUnit::Number(b)) => {
                a.len().cmp(&b.len()).then_with(|| a.cmp(b))
            }
            (NatUnit::Number(_), NatUnit::Char(rank)) => DIGIT_SORT_RANK.cmp(rank),
            (NatUnit::Char(rank), NatUnit::Number(_)) => rank.cmp(&DIGIT_SORT_RANK),
            (NatUnit::Char(a), NatUnit::Char(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for NatUnit {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct NaturalKey {
    units: Vec<NatUnit>,
    original: String,
}

impl NaturalKey {
    fn new(name: &str) -> Self {
        let mut chars = Vec::with_capacity(name.len());
        for ch in name.chars() {
            for lower in ch.to_lowercase() {
                chars.push(lower);
            }
        }

        let mut units = Vec::new();
        let mut i = 0;
        while i < chars.len() {
            let ch = chars[i];
            if ch.is_ascii_digit() {
                let start = i;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                let digits = &chars[start..i];
                let significant: Vec<u8> = match digits.iter().position(|&c| c != '0') {
                    Some(pos) => digits[pos..].iter().map(|&c| c as u8).collect(),
                    None => vec![b'0'],
                };
                units.push(NatUnit::Number(significant));
            } else {
                units.push(NatUnit::Char(char_rank(ch)));
                i += 1;
            }
        }

        Self {
            units,
            original: name.to_string(),
        }
    }
}

impl Ord for NaturalKey {
    fn cmp(&self, other: &Self) -> Ordering {
        self.units
            .cmp(&other.units)
            .then_with(|| self.original.cmp(&other.original))
    }
}

impl PartialOrd for NaturalKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn char_rank(ch: char) -> u32 {
    if let Some(rank) = cyrillic_rank(ch) {
        return rank;
    }
    if ch.is_ascii_lowercase() {
        return 2000 + (ch as u32 - 'a' as u32);
    }
    if ch.is_ascii() {
        return 100 + ch as u32;
    }
    3000 + ch as u32
}

fn cyrillic_rank(ch: char) -> Option<u32> {
    let rank = match ch {
        'а' => 0,
        'б' => 1,
        'в' => 2,
        'г' => 3,
        'д' => 4,
        'е' => 5,
        'ё' => 6,
        'ж' => 7,
        'з' => 8,
        'и' => 9,
        'й' => 10,
        'к' => 11,
        'л' => 12,
        'м' => 13,
        'н' => 14,
        'о' => 15,
        'п' => 16,
        'р' => 17,
        'с' => 18,
        'т' => 19,
        'у' => 20,
        'ф' => 21,
        'х' => 22,
        'ц' => 23,
        'ч' => 24,
        'ш' => 25,
        'щ' => 26,
        'ъ' => 27,
        'ы' => 28,
        'ь' => 29,
        'э' => 30,
        'ю' => 31,
        'я' => 32,
        _ => return None,
    };
    Some(1000 + rank)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::tiny;
    use crate::model::Item;
    use chrono::{TimeZone, Utc};

    fn ms(year: i32, month: u32, day: u32, hour: u32, min: u32, sec: u32) -> i64 {
        Utc.with_ymd_and_hms(year, month, day, hour, min, sec)
            .single()
            .expect("valid UTC timestamp")
            .timestamp_millis()
    }

    fn sample(id: &str, name: &str, size: Option<u64>, date: Option<i64>) -> Item {
        let mut item = tiny().into_iter().next().expect("tiny fixture");
        item.id = id.to_string();
        item.version = "v1".to_string();
        item.name = name.to_string();
        item.size = size;
        item.taken_ms = date;
        item.modified_ms = date;
        item.added_ms = date;
        item
    }

    fn ids(items: &[Item]) -> Vec<String> {
        items.iter().map(|item| item.id.clone()).collect()
    }

    fn keys(items: &[Item]) -> Vec<String> {
        items.iter().map(|item| item.key()).collect()
    }

    fn names(items: &[Item]) -> Vec<String> {
        items.iter().map(|item| item.name.clone()).collect()
    }

    #[test]
    fn month_handles_utc_offsets_and_local_midnight() {
        let boundary = ms(2024, 2, 29, 21, 0, 0);
        let at_midnight = sample("a", "a.jpg", Some(1), Some(boundary));
        assert_eq!(month(&at_midnight, "UTC"), "2024-02");
        assert_eq!(month(&at_midnight, "+03:00"), "2024-03");
        assert_eq!(month(&at_midnight, "+0300"), "2024-03");
        assert_eq!(month(&at_midnight, "+03"), "2024-03");
        assert_eq!(month(&at_midnight, "Europe/Moscow"), "2024-03");
        assert_eq!(month(&at_midnight, "America/New_York"), "2024-02");

        let before = sample("b", "b.jpg", Some(1), Some(boundary - 1));
        assert_eq!(month(&before, "+03:00"), "2024-02");
        assert_eq!(month(&before, "Europe/Moscow"), "2024-02");
    }

    #[test]
    fn month_tracks_dst_transitions() {
        // Europe/Berlin switched to CEST on 2024-03-31 at 01:00 UTC.
        let spring = sample(
            "spring",
            "spring.jpg",
            Some(1),
            Some(ms(2024, 3, 31, 22, 30, 0)),
        );
        assert_eq!(month(&spring, "Europe/Berlin"), "2024-04");
        assert_eq!(month(&spring, "+01:00"), "2024-03");

        // DST ended on 2024-10-27, so 22:30 UTC is 23:30 CET.
        let autumn = sample(
            "autumn",
            "autumn.jpg",
            Some(1),
            Some(ms(2024, 10, 31, 22, 30, 0)),
        );
        assert_eq!(month(&autumn, "Europe/Berlin"), "2024-10");
        assert_eq!(month(&autumn, "+02:00"), "2024-11");
    }

    #[test]
    fn month_handles_year_rollover_and_negative_offsets() {
        let item = sample(
            "rollover",
            "rollover.jpg",
            Some(1),
            Some(ms(2023, 12, 31, 23, 30, 0)),
        );
        assert_eq!(month(&item, "UTC"), "2023-12");
        assert_eq!(month(&item, "utc"), "2023-12");
        assert_eq!(month(&item, "+03:00"), "2024-01");
        assert_eq!(month(&item, "America/Los_Angeles"), "2023-12");

        let local_midday = sample("noon", "noon.jpg", Some(1), Some(ms(2024, 1, 1, 5, 30, 0)));
        assert_eq!(month(&local_midday, "-05:30"), "2024-01");
        let before_midnight = sample(
            "before",
            "before.jpg",
            Some(1),
            Some(ms(2024, 1, 1, 5, 29, 0)),
        );
        assert_eq!(month(&before_midnight, "-05:30"), "2023-12");
    }

    #[test]
    fn month_handles_leap_day_and_unknown_dates() {
        let leap = sample("leap", "leap.jpg", Some(1), Some(ms(2024, 2, 29, 12, 0, 0)));
        assert_eq!(month(&leap, "UTC"), "2024-02");

        let missing = sample("missing", "missing.jpg", None, None);
        assert_eq!(month(&missing, "UTC"), "unknown");
        let zero = sample("zero", "zero.jpg", Some(0), Some(0));
        assert_eq!(month(&zero, "UTC"), "unknown");
        let negative = sample("negative", "negative.jpg", None, Some(-1));
        assert_eq!(month(&negative, "UTC"), "unknown");
        let huge = sample("huge", "huge.jpg", None, Some(i64::MAX));
        assert_eq!(month(&huge, "UTC"), "unknown");
        let far_future = sample("future", "future.jpg", None, Some(ms(9999, 1, 1, 0, 0, 0)));
        assert_eq!(month(&far_future, "UTC"), "unknown");

        assert_eq!(month(&leap, "Not/AZone"), "unknown");
        assert_eq!(month(&leap, "+25:00"), "unknown");
    }

    #[test]
    fn shuffle_is_deterministic_and_without_repetitions() {
        let mut first = tiny();
        let mut second = tiny();
        order(&mut first, "shuffle", 42, first.len());
        order(&mut second, "shuffle", 42, second.len());
        assert_eq!(ids(&first), ids(&second));

        let mut all = tiny();
        order(&mut all, "shuffle", 7, all.len());
        let mut unique = ids(&all);
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), all.len());

        let fresh = tiny();
        assert_eq!(all.len(), fresh.len());
        let mut original = ids(&fresh);
        original.sort();
        let mut shuffled = ids(&all);
        shuffled.sort();
        assert_eq!(shuffled, original);
    }

    #[test]
    fn partial_shuffle_matches_full_prefix() {
        let mut full = tiny();
        let mut partial = tiny();
        let len = full.len();
        order(&mut full, "shuffle", 99, len);
        order(&mut partial, "shuffle", 99, 5);

        assert_eq!(ids(&partial[..5]), ids(&full[..5]));
        let mut prefix = ids(&partial[..5]);
        prefix.sort();
        prefix.dedup();
        assert_eq!(prefix.len(), 5);
    }

    #[test]
    fn shuffle_respects_zero_and_oversized_limits() {
        let mut untouched = tiny();
        let before = ids(&untouched);
        order(&mut untouched, "shuffle", 5, 0);
        assert_eq!(ids(&untouched), before);

        let mut oversized = tiny();
        let len = oversized.len();
        order(&mut oversized, "shuffle", 5, len + 100);
        assert_eq!(oversized.len(), len);
        let mut unique = ids(&oversized);
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), len);
    }

    #[test]
    fn date_sorts_place_unknown_last_in_both_directions() {
        let make = || {
            vec![
                sample("old", "old.jpg", Some(100), Some(ms(2020, 1, 1, 0, 0, 0))),
                sample("mid", "mid.jpg", Some(300), Some(ms(2022, 1, 1, 0, 0, 0))),
                sample("new", "new.jpg", Some(200), Some(ms(2024, 1, 1, 0, 0, 0))),
                sample("missing", "missing.jpg", None, None),
                sample("zero", "zero.jpg", None, Some(0)),
            ]
        };

        let mut newest = make();
        order(&mut newest, "newest", 0, newest.len());
        assert_eq!(&ids(&newest)[..3], &["new", "mid", "old"]);
        let tail = &ids(&newest)[3..];
        assert!(tail.contains(&"missing".to_string()));
        assert!(tail.contains(&"zero".to_string()));

        let mut oldest = make();
        order(&mut oldest, "oldest", 0, oldest.len());
        assert_eq!(&ids(&oldest)[..3], &["old", "mid", "new"]);
        let tail = &ids(&oldest)[3..];
        assert!(tail.contains(&"missing".to_string()));
        assert!(tail.contains(&"zero".to_string()));
    }

    #[test]
    fn size_sorts_place_unknown_last_in_both_directions() {
        let make = || {
            vec![
                sample(
                    "small",
                    "small.jpg",
                    Some(100),
                    Some(ms(2024, 1, 1, 0, 0, 0)),
                ),
                sample("big", "big.jpg", Some(300), Some(ms(2024, 1, 1, 0, 0, 0))),
                sample(
                    "medium",
                    "medium.jpg",
                    Some(200),
                    Some(ms(2024, 1, 1, 0, 0, 0)),
                ),
                sample("empty", "empty.jpg", Some(0), Some(ms(2024, 1, 1, 0, 0, 0))),
                sample(
                    "unknown",
                    "unknown.jpg",
                    None,
                    Some(ms(2024, 1, 1, 0, 0, 0)),
                ),
            ]
        };

        let mut largest = make();
        order(&mut largest, "largest", 0, largest.len());
        assert_eq!(
            ids(&largest),
            &["big", "medium", "small", "empty", "unknown"]
        );

        let mut smallest = make();
        order(&mut smallest, "smallest", 0, smallest.len());
        assert_eq!(
            ids(&smallest),
            &["empty", "small", "medium", "big", "unknown"]
        );
    }

    #[test]
    fn natural_name_order_handles_numbers_and_russian() {
        let make = |entries: &[(&str, &str)]| {
            entries
                .iter()
                .map(|(id, name)| sample(id, name, Some(1), Some(ms(2024, 1, 1, 0, 0, 0))))
                .collect::<Vec<_>>()
        };

        let mut numbered = make(&[
            ("a", "clip10"),
            ("b", "clip2"),
            ("c", "clip1"),
            ("d", "doc100.pdf"),
            ("e", "doc20.pdf"),
        ]);
        order(&mut numbered, "name", 0, numbered.len());
        assert_eq!(
            names(&numbered),
            &["clip1", "clip2", "clip10", "doc20.pdf", "doc100.pdf"]
        );

        // Case-insensitive primary ordering: apple before Banana.
        let mut cased = make(&[("a", "Banana"), ("b", "apple"), ("c", "cherry")]);
        order(&mut cased, "name", 0, cased.len());
        assert_eq!(names(&cased), &["apple", "Banana", "cherry"]);

        // Russian alphabet order with Ё after Е and before Ж.
        let mut russian = make(&[
            ("a", "Яблоко"),
            ("b", "Ёлка"),
            ("c", "Ель"),
            ("d", "апельсин"),
            ("e", "Берег"),
            ("f", "Жук"),
        ]);
        order(&mut russian, "name", 0, russian.len());
        assert_eq!(
            names(&russian),
            &["апельсин", "Берег", "Ель", "Ёлка", "Жук", "Яблоко"]
        );

        assert!(NaturalKey::new("clip2") < NaturalKey::new("clip10"));
        assert!(NaturalKey::new("Ёлка") > NaturalKey::new("Ель"));
    }

    #[test]
    fn reverse_name_is_reverse_natural_order() {
        let make = || {
            vec![
                sample("a", "clip10", Some(1), Some(ms(2024, 1, 1, 0, 0, 0))),
                sample("b", "clip2", Some(1), Some(ms(2024, 1, 1, 0, 0, 0))),
                sample("c", "clip1", Some(1), Some(ms(2024, 1, 1, 0, 0, 0))),
                sample("d", "Ёлка", Some(1), Some(ms(2024, 1, 1, 0, 0, 0))),
                sample("e", "Ель", Some(1), Some(ms(2024, 1, 1, 0, 0, 0))),
            ]
        };
        let mut ascending = make();
        let mut descending = make();
        order(&mut ascending, "name", 0, ascending.len());
        order(&mut descending, "reverseName", 0, descending.len());
        let mut expected = ids(&ascending);
        expected.reverse();
        assert_eq!(ids(&descending), expected);
    }

    #[test]
    fn ties_are_deterministic_independent_of_input_order() {
        let date = Some(ms(2024, 6, 15, 12, 0, 0));
        let entries = [("id-a", "same"), ("id-b", "same"), ("id-c", "same")];
        for mode in [
            "newest",
            "oldest",
            "largest",
            "smallest",
            "name",
            "reverseName",
        ] {
            let mut forward: Vec<Item> = entries
                .iter()
                .map(|(id, name)| sample(id, name, Some(10), date))
                .collect();
            let mut reversed: Vec<Item> = entries
                .iter()
                .rev()
                .map(|(id, name)| sample(id, name, Some(10), date))
                .collect();
            order(&mut forward, mode, 0, forward.len());
            order(&mut reversed, mode, 0, reversed.len());
            assert_eq!(ids(&forward), ids(&reversed), "mode {mode}");
            assert_eq!(keys(&forward), keys(&reversed), "mode {mode}");
            assert!(
                keys(&forward).windows(2).all(|pair| pair[0] <= pair[1]),
                "mode {mode}"
            );
        }
    }

    #[test]
    fn name_ties_use_key_ascending_in_both_name_modes() {
        for mode in ["name", "reverseName"] {
            let mut items = vec![
                sample("id-c", "same", Some(1), None),
                sample("id-a", "same", Some(1), None),
                sample("id-b", "same", Some(1), None),
            ];
            order(&mut items, mode, 0, items.len());
            let mut ordered_keys = keys(&items);
            let mut expected = ordered_keys.clone();
            expected.sort();
            assert_eq!(ordered_keys, expected, "mode {mode}");
            ordered_keys.dedup();
            assert_eq!(ordered_keys.len(), 3);
        }
    }

    #[test]
    fn sorted_modes_respect_limit_prefix() {
        for mode in [
            "newest",
            "oldest",
            "largest",
            "smallest",
            "name",
            "reverseName",
        ] {
            let mut full = tiny();
            let mut limited = tiny();
            let len = full.len();
            order(&mut full, mode, 0, len);
            order(&mut limited, mode, 0, 3);
            assert_eq!(ids(&limited[..3]), ids(&full[..3]), "mode {mode}");
            assert_eq!(limited.len(), len, "mode {mode}");
        }
    }
}
