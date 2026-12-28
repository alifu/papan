//! `mark_for_removal`: lists, and nothing else.

use serde_json::json;

use super::super::write::tests::{args, fixture};
use super::*;

#[test]
fn marks_without_deleting() {
    let f = fixture();
    crate::mcp::write::create_request(
        &f.app(),
        args(json!({"collection_id": f.id, "name": "R", "kind": "http"})),
    )
    .unwrap();
    let ask = json!({
        "collection_id": f.id,
        "items": [{"type": "request", "path": "r.http.yaml"}, {"type": "collection"}]
    });

    let done = mark_for_removal(&f.app(), args(ask.clone())).unwrap();
    let again = mark_for_removal(&f.app(), args(ask)).unwrap();

    assert_eq!(done["marked"], 2);
    assert_eq!(again["marked"], 0);
    assert_eq!(again["already_listed"], 2);
    assert!(done["note"]
        .as_str()
        .unwrap()
        .contains("Nothing was deleted"));
    let store = Store::open_existing(&f.app()).unwrap();
    assert_eq!(store.pending_removals().unwrap().len(), 2);
    assert_eq!(store.collection_ids(), vec![f.id.clone()]);
    assert_eq!(store.read_tree(&f.id).unwrap().children.len(), 1);
}

#[test]
fn refuses_unknown_arguments_and_empty_lists() {
    let f = fixture();
    let unknown = json!({"collection_id": f.id, "items": [], "confirm": true});

    assert!(serde_json::from_value::<MarkForRemovalArgs>(unknown).is_err());
    let empty = json!({"collection_id": f.id, "items": []});
    assert!(mark_for_removal(&f.app(), args(empty)).is_err());
}
