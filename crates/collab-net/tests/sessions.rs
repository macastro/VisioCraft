//! Two engine sessions editing one room through the hub converge; viewers can't edit;
//! history restore; follow.

use visiocraft_collab_net::{Hub, Out, Role, Wire};
use visiocraft_engine::Session;

/// Delivers everything queued by the sessions through the hub until quiet.
fn pump(hub: &mut Hub, peers: &mut [(&str, &mut Session)]) {
    for _ in 0..20 {
        let mut any = false;
        let mut deliveries: Vec<(Option<String>, Option<String>, Wire)> = Vec::new(); // (only, except, msg)
        for (id, s) in peers.iter_mut() {
            for w in s.collab_flush() {
                any = true;
                for o in hub.handle(id, w) {
                    match o {
                        Out::Me(w) => deliveries.push((Some(id.to_string()), None, w)),
                        Out::All(_, w) => deliveries.push((None, None, w)),
                        Out::Others(_, w) => deliveries.push((None, Some(id.to_string()), w)),
                    }
                }
            }
        }
        for (only, except, w) in deliveries {
            for (id, s) in peers.iter_mut() {
                if only.as_deref().is_some_and(|o| o != *id) || except.as_deref() == Some(*id) {
                    continue;
                }
                s.collab_receive(w.clone());
            }
        }
        if !any {
            return;
        }
    }
}

#[test]
fn two_sessions_converge_and_restore() {
    let mut hub = Hub::new(None);
    let owner = hub.open_room("sala", None);
    let editor = hub.grant("sala", Role::Editor).unwrap_or_default();
    let viewer = hub.grant("sala", Role::Viewer).unwrap_or_default();
    let (ida, idb, idc) = (hub.connect(), hub.connect(), hub.connect());
    let mut a = Session::new();
    // A hosts: its drawing goes into the room.
    a.run_str("shape.add", r#"{"master":"flow.process","text":"Inicio","x":2,"y":8}"#).unwrap();
    a.run_str("collab.join", &format!(r#"{{"url":"ws://x","room":"sala","token":"{owner}","name":"Ana","share":true}}"#)).unwrap();
    let mut b = Session::new();
    b.run_str("collab.join", &format!(r#"{{"url":"ws://x","room":"sala","token":"{editor}","name":"Luis"}}"#)).unwrap();
    let mut c = Session::new();
    c.run_str("collab.join", &format!(r#"{{"url":"ws://x","room":"sala","token":"{viewer}","name":"Eva"}}"#)).unwrap();
    pump(&mut hub, &mut [(&ida, &mut a), (&idb, &mut b), (&idc, &mut c)]);
    assert_eq!(b.doc.pages, a.doc.pages, "B got A's drawing");
    // Concurrent edits from A and B.
    a.run_str("shape.add", r#"{"master":"flow.decision","text":"¿OK?","x":2,"y":6}"#).unwrap();
    b.run_str("shape.add", r#"{"master":"flow.terminator","text":"Fin","x":2,"y":4}"#).unwrap();
    pump(&mut hub, &mut [(&ida, &mut a), (&idb, &mut b), (&idc, &mut c)]);
    let room = hub.doc("sala").cloned().unwrap_or_default();
    for s in [&a, &b, &c] {
        assert_eq!(s.doc.page(1).map(|p| p.shapes.len()), Some(3));
        assert_eq!(s.doc.page(1).map(|p| p.shapes.keys().collect::<Vec<_>>()), room.page(1).map(|p| p.shapes.keys().collect::<Vec<_>>()));
    }
    // The viewer's edit stays local and is refused by the room.
    c.run_str("shape.add", r#"{"master":"flow.process","x":5,"y":5}"#).unwrap();
    pump(&mut hub, &mut [(&ida, &mut a), (&idb, &mut b), (&idc, &mut c)]);
    assert_eq!(hub.doc("sala").and_then(|d| d.page(1)).map(|p| p.shapes.len()), Some(3));
    // History: restore the first revision (A's shared drawing only).
    a.run_str("history.list", "").unwrap();
    pump(&mut hub, &mut [(&ida, &mut a), (&idb, &mut b), (&idc, &mut c)]);
    let revs = a.run_str("history.list", "").unwrap();
    assert!(revs["revisions"].as_array().is_some_and(|r| r.len() >= 3), "{revs}");
    a.run_str("history.restore", r#"{"seq":1}"#).unwrap();
    pump(&mut hub, &mut [(&ida, &mut a), (&idb, &mut b), (&idc, &mut c)]);
    assert_eq!(a.doc.page(1).map(|p| p.shapes.len()), Some(1));
    assert_eq!(b.doc.page(1).map(|p| p.shapes.len()), Some(1));
    // Follow: B follows A, A moves to page 2.
    b.run_str("collab.follow", r#"{"who":"Ana"}"#).unwrap();
    a.run_str("page.add", "").unwrap();
    pump(&mut hub, &mut [(&ida, &mut a), (&idb, &mut b), (&idc, &mut c)]);
    let p2 = a.page;
    a.collab_presence(Some((1.0, 1.0)), Some([0.0, 0.0, 5.0, 5.0]));
    pump(&mut hub, &mut [(&ida, &mut a), (&idb, &mut b), (&idc, &mut c)]);
    assert_eq!(b.page, p2);
    assert_eq!(b.live.as_ref().and_then(|l| l.follow_view), Some([0.0, 0.0, 5.0, 5.0]));
    // Invite links: only the owner.
    assert!(b.run_str("collab.invite", r#"{"role":"viewer"}"#).is_err());
    a.run_str("collab.invite", r#"{"role":"viewer"}"#).unwrap();
    pump(&mut hub, &mut [(&ida, &mut a), (&idb, &mut b), (&idc, &mut c)]);
    assert!(a.live.as_ref().and_then(|l| l.invite.clone()).is_some());
}
