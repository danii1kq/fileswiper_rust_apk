use fileswiper_native::{
    model::{Capability, Item},
    review::{Command, Review},
    store::Store,
};
use serde_json::json;

#[test]
fn opens_v151_database_and_keeps_the_next_card_after_a_failed_write() {
    let path =
        std::env::temp_dir().join(format!("fileswiper-upgrade-{}.db", rand::random::<u64>()));
    let files: Vec<Item> = ["a", "b"]
        .into_iter()
        .map(|id| Item {
            id: id.into(),
            version: "1".into(),
            name: format!("{id}.jpg"),
            family: "photo".into(),
            album_id: "demo".into(),
            album: "Camera".into(),
            size: Some(2000),
            taken_ms: Some(1735689600000),
            modified_ms: None,
            added_ms: None,
            capability: Capability::Trash,
            protected: false,
        })
        .collect();
    // Version 1.5.1 persisted the active queue and ledger, with no resume fields.
    let old = json!({
        "revision":2,"items":[],"family":"photo","sort":"oldest","order_initialized":true,
        "period":"2025-01","pending":[],"shuffle_seed":null,
        "log":{
            "active":"photo/oldest/2025-01","edit":null,
            "decisions":{"1:a:1:1":{"verdict":"mark","session":0,"event":1}},
            "books":{"photo/oldest/2025-01":{
                "id":0,"zone":"UTC","queue":["1:a:1:1","1:b:1:1"],"cursor":1,
                "changes":[{"key":"1:a:1:1","position":0,"event":1,"previous":null}]
            }}
        }
    });
    {
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute_batch("CREATE TABLE library (scope TEXT PRIMARY KEY,revision INTEGER NOT NULL,snapshot TEXT NOT NULL); PRAGMA user_version=1;").unwrap();
        db.execute(
            "INSERT INTO library VALUES ('device',2,?1)",
            [old.to_string()],
        )
        .unwrap();
    }
    {
        let db = Store::open(&path).unwrap();
        let mut state = db.read::<Review>("device").unwrap();
        state.replace(files.clone(), true, "UTC");
        let view = state.view("UTC");
        assert_eq!(view["resume"]["remaining"], 1);
        assert_eq!(view["scopeCount"], 1);
        assert_eq!(view["current"]["name"], "b.jpg");
        assert_eq!(view["canUndo"], true);
        state
            .apply(
                Command::Filter {
                    family: "video".into(),
                    sort: "name".into(),
                },
                "UTC",
            )
            .unwrap();
        state.revision = 3;
        db.save("device", 2, &state).unwrap();
        assert!(db.save("device", 2, &old).is_err());
    }
    {
        let db = Store::open(&path).unwrap();
        let mut state = db.read::<Review>("device").unwrap();
        state.replace(files, true, "UTC");
        assert_eq!(state.view("UTC")["family"], "video");
        state.apply(Command::Resume, "UTC").unwrap();
        assert_eq!(state.view("UTC")["current"]["name"], "b.jpg");
        state
            .apply(Command::Review { global: false }, "UTC")
            .unwrap();
        assert_eq!(state.view("UTC")["marks"][0]["name"], "a.jpg");
        assert!(!state.pending());
    }
    std::fs::remove_file(path).unwrap();
}
