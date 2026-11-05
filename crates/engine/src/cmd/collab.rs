//! Live collaboration and revision history. The commands only queue messages; the app's
//! transport connects (programmatic calls never open dialogs).

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use super::{NoParams, ok};
use crate::live::{Live, parse_role, role_name};
use crate::registry::{Registry, m};
use crate::{Session, fail};
use visiocraft_collab::Wire;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct JoinParams {
    /// `ws://host:port`.
    pub url: String,
    pub room: String,
    /// Invite token.
    pub token: String,
    #[serde(default)]
    pub name: Option<String>,
    /// Upload this drawing into the room after joining.
    #[serde(default)]
    pub share: bool,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartParams {
    /// Port to host on (7991 by default).
    #[serde(default)]
    pub port: Option<u16>,
    #[serde(default)]
    pub room: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct InviteParams {
    /// `editor`, `commenter` or `viewer`.
    pub role: String,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FollowParams {
    /// Collaborator id or name; omitted = stop following.
    #[serde(default)]
    pub who: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PresenceParams {
    #[serde(default)]
    pub x: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreParams {
    /// The revision (sequence number) to go back to.
    pub seq: u64,
}

fn live(s: &mut Session) -> Result<&mut Live, crate::CmdError> {
    match s.live.as_mut() {
        Some(l) => Ok(l),
        None => fail("not in a live session (collab.join or collab.start first)"),
    }
}

fn clean(s: &str, n: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(n).collect()
}

pub fn register(r: &mut Registry) {
    r.add(m("collab.join", "Join Live Session", "Unirse a sesión en vivo", "Review", "Collaborate").ro(), |s, p: JoinParams| {
        if !(p.url.starts_with("ws://") || p.url.starts_with("wss://")) {
            return fail("url must start with ws:// or wss://");
        }
        let name = clean(p.name.as_deref().unwrap_or(&s.user), 40);
        let mut l = Live::new(&clean(&p.url, 200), &clean(&p.room, 64), &clean(&p.token, 128), &name);
        l.share = p.share;
        s.live = Some(Box::new(l));
        Ok(json!({"connecting": p.url, "room": p.room}))
    });
    r.add(m("collab.start", "Share Live", "Compartir en vivo", "Review", "Collaborate").ro(), |s, p: StartParams| {
        let port = p.port.unwrap_or(7991);
        let room = clean(p.room.as_deref().unwrap_or("dibujo"), 64);
        let name = clean(p.name.as_deref().unwrap_or(&s.user), 40);
        // The app hosts the server, fills in the owner token and connects; this drawing is shared.
        let mut l = Live::new(&format!("ws://127.0.0.1:{port}"), &room, "", &name);
        l.host = Some(port);
        l.share = true;
        l.outbox.clear();
        s.live = Some(Box::new(l));
        Ok(json!({"host": port, "room": room}))
    });
    r.add(m("collab.leave", "Leave Live Session", "Salir de la sesión", "Review", "Collaborate").ro(), |s, _: NoParams| {
        s.live = None;
        ok()
    });
    r.add(m("collab.status", "Live Session Status", "Estado de la sesión", "Review", "Collaborate").ro(), |s, _: NoParams| {
        Ok(match &s.live {
            None => json!({"live": false}),
            Some(l) => json!({
                "live": true, "connected": l.connected, "room": l.room, "url": l.url, "me": l.me,
                "role": l.role.map(role_name), "status": l.status, "follow": l.follow,
                "peers": l.peers.iter().map(|p| json!({"id": p.client, "name": p.name, "color": p.color, "page": p.page, "cursor": p.cursor})).collect::<Vec<_>>(),
            }),
        })
    });
    r.add(m("collab.invite", "Invite", "Invitar", "Review", "Collaborate").ro(), |s, p: InviteParams| {
        let Some(role) = parse_role(&p.role) else { return fail("role: editor, commenter or viewer") };
        let l = live(s)?;
        if l.role != Some(visiocraft_collab::Role::Owner) {
            return fail("only the owner can invite");
        }
        l.outbox.push(Wire::Invite { role });
        let last = l.invite.as_ref().map(|(t, r)| json!({"token": t, "role": role_name(*r), "url": l.url, "room": l.room}));
        Ok(json!({"requested": role_name(role), "last": last}))
    });
    r.add(m("collab.presence", "Send Presence", "Enviar presencia", "Review", "Collaborate").ro(), |s, p: PresenceParams| {
        live(s)?;
        let cursor = p.x.zip(p.y);
        s.collab_presence(cursor, None);
        ok()
    });
    r.add(m("collab.follow", "Follow", "Seguir", "Review", "Collaborate").ro(), |s, p: FollowParams| {
        let l = live(s)?;
        l.follow = match p.who {
            None => None,
            Some(w) => match l.peers.iter().find(|q| q.client == w || q.name == w) {
                Some(q) => Some(q.client.clone()),
                None => return fail(format!("no collaborator called {w}")),
            },
        };
        l.follow_view = None;
        Ok(json!({"following": l.follow}))
    });
    r.add(m("history.list", "Version History", "Historial de versiones", "Review", "History").ro(), |s, _: NoParams| {
        let l = live(s)?;
        l.outbox.push(Wire::History);
        Ok(json!({"revisions": l.revisions.iter().map(|r| json!({"seq": r.seq, "by": r.client, "ops": r.ops})).collect::<Vec<_>>()}))
    });
    r.add(m("history.restore", "Restore Version", "Restaurar versión", "Review", "History").ro(), |s, p: RestoreParams| {
        let l = live(s)?;
        if !l.can_edit() {
            return fail("your role can't restore versions");
        }
        l.outbox.push(Wire::Restore { seq: p.seq });
        Ok(json!({"restoring": p.seq}))
    });
}
