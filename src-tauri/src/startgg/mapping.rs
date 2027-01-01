use serde_json::Value;

use crate::startgg::{
    BracketPartner, BracketPlayer, BracketSet, BracketStanding, ImportedPlayer,
    StartGGParticipantNode, StartGGPlayerProfileNode, StartGGProfileLookup, StartGGSetNode,
    StartGGStandingNode, StartGGStationNode, StartGGStreamQueueSetNode, StartGGUserNode,
    StreamQueueEvent, StreamQueueSet,
};
use crate::util::countries::resolve_country_code;
use crate::util::url::normalize_avatar_url;

fn extract_user_metadata(user: Option<&StartGGUserNode>) -> (String, String, String, String) {
    let mut twitter = String::new();
    let mut twitch = String::new();

    if let Some(auths) = user.and_then(|u| u.authorizations.as_ref()) {
        if let Some(tw) = auths.iter().find(|a| {
            a.auth_type
                .as_deref()
                .map(|t| t.eq_ignore_ascii_case("TWITTER"))
                .unwrap_or(false)
        }) {
            if let Some(ref ext) = tw.external_username {
                if !ext.is_empty() {
                    twitter = ext.trim().to_string();
                }
            }
        }

        if let Some(tch) = auths.iter().find(|a| {
            a.auth_type
                .as_deref()
                .map(|t| t.eq_ignore_ascii_case("TWITCH"))
                .unwrap_or(false)
        }) {
            if let Some(ref ext) = tch.external_username {
                if !ext.is_empty() {
                    twitch = ext.trim().to_string();
                }
            }
        }
    }

    let mut avatar_url = String::new();
    if let Some(images) = user.and_then(|u| u.images.as_ref()) {
        if !images.is_empty() {
            let img = images
                .iter()
                .find(|i| i.image_type.as_deref() == Some("profile"))
                .or_else(|| images.first());
            if let Some(url) = img.and_then(|i| i.url.as_ref()) {
                avatar_url = normalize_avatar_url(url);
            }
        }
    }

    let country_opt = user
        .and_then(|u| u.location.as_ref())
        .and_then(|loc| loc.country.as_deref());
    let country = resolve_country_code(country_opt);

    (twitter, twitch, avatar_url, country)
}

pub fn map_user_profile(user: &StartGGUserNode) -> Option<StartGGProfileLookup> {
    let (twitter, twitch, avatar_url, country) = extract_user_metadata(Some(user));
    let slug = user
        .slug
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let player_id = user
        .player
        .as_ref()
        .map(|p| p.id.to_string())
        .filter(|s| !s.is_empty());
    let user_id = user
        .id
        .as_ref()
        .map(ToString::to_string)
        .filter(|s| !s.is_empty());

    let startgg_id = slug.clone().or(player_id).or(user_id)?;
    let gamertag = user
        .player
        .as_ref()
        .and_then(|p| p.gamer_tag.as_deref())
        .or(user.name.as_deref())
        .unwrap_or("")
        .trim()
        .to_string();
    let team = user
        .player
        .as_ref()
        .and_then(|p| p.prefix.as_deref())
        .unwrap_or("")
        .trim()
        .to_string();
    let name = user.name.as_deref().unwrap_or("").trim().to_string();

    Some(StartGGProfileLookup {
        startgg_id,
        slug,
        gamertag,
        name,
        team,
        country,
        twitter,
        twitch,
        avatar_url,
        tournament_name: None,
    })
}

pub fn map_player_profile(player: &StartGGPlayerProfileNode) -> Option<StartGGProfileLookup> {
    let (twitter, twitch, avatar_url, country) = extract_user_metadata(player.user.as_ref());
    let slug = player
        .user
        .as_ref()
        .and_then(|u| u.slug.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let pid = player.id.to_string();
    let startgg_id = slug.clone().unwrap_or(pid);
    if startgg_id.is_empty() {
        return None;
    }

    let gamertag = player.gamer_tag.as_deref().unwrap_or("").trim().to_string();
    let team = player.prefix.as_deref().unwrap_or("").trim().to_string();
    let name = player
        .user
        .as_ref()
        .and_then(|u| u.name.as_deref())
        .unwrap_or("")
        .trim()
        .to_string();

    Some(StartGGProfileLookup {
        startgg_id,
        slug,
        gamertag,
        name,
        team,
        country,
        twitter,
        twitch,
        avatar_url,
        tournament_name: None,
    })
}

pub fn map_participant_profile(
    participant: &StartGGParticipantNode,
    tournament_name: Option<String>,
) -> Option<StartGGProfileLookup> {
    let gamertag = participant
        .gamer_tag
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_string();
    if gamertag.is_empty() {
        return None;
    }

    let (twitter, twitch, avatar_url, country) = extract_user_metadata(participant.user.as_ref());
    let slug = participant
        .user
        .as_ref()
        .and_then(|u| u.slug.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let pid = participant.id.to_string();
    let startgg_id = slug.clone().unwrap_or(pid);
    let name = participant
        .user
        .as_ref()
        .and_then(|u| u.name.as_deref())
        .unwrap_or("")
        .trim()
        .to_string();

    Some(StartGGProfileLookup {
        startgg_id,
        slug,
        gamertag,
        name,
        team: participant
            .prefix
            .as_deref()
            .unwrap_or("")
            .trim()
            .to_string(),
        country,
        twitter,
        twitch,
        avatar_url,
        tournament_name,
    })
}

pub fn map_participant(participant: &StartGGParticipantNode) -> Option<ImportedPlayer> {
    let player_id = participant.id.to_string();
    let gamertag = participant
        .gamer_tag
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_string();
    if gamertag.is_empty() {
        return None;
    }

    let (twitter, twitch, avatar_url, country) = extract_user_metadata(participant.user.as_ref());

    Some(ImportedPlayer {
        id: player_id.clone(),
        gamertag: gamertag.clone(),
        name: gamertag,
        team: participant
            .prefix
            .as_deref()
            .unwrap_or("")
            .trim()
            .to_string(),
        country,
        twitter,
        twitch: Some(twitch),
        avatar_url: Some(avatar_url),
        startgg_id: Some(player_id),
        challonge_id: None,
        seed: None,
        final_rank: None,
        checked_in: None,
        checked_in_at: None,
        misc: None,
        active: None,
    })
}

pub fn format_station_name(station: Option<&StartGGStationNode>) -> Option<String> {
    let number = station?.number.as_ref()?;
    if let Some(n) = number.as_i64() {
        return Some(format!("Station {}", n));
    }
    if let Some(s) = number.as_str() {
        let trimmed = s.trim();
        if !trimmed.is_empty() {
            return Some(format!("Station {}", trimmed));
        }
    }
    None
}

pub fn map_set(s: &StartGGSetNode) -> BracketSet {
    let slot0 = s.slots.first();
    let slot1 = s.slots.get(1);

    let p1_entrant = slot0.and_then(|sl| sl.entrant.as_ref());
    let p2_entrant = slot1.and_then(|sl| sl.entrant.as_ref());
    let p1_participant = p1_entrant.and_then(|e| e.participants.first());
    let p2_participant = p2_entrant.and_then(|e| e.participants.first());
    let p1_partner = p1_entrant
        .and_then(|e| e.participants.get(1))
        .map(|p| BracketPartner {
            id: p.id.to_string(),
            gamertag: p.gamer_tag.clone(),
            team: p.prefix.clone(),
        });
    let p2_partner = p2_entrant
        .and_then(|e| e.participants.get(1))
        .map(|p| BracketPartner {
            id: p.id.to_string(),
            gamertag: p.gamer_tag.clone(),
            team: p.prefix.clone(),
        });

    let state = match s.state {
        Some(2) => "in_progress".to_string(),
        Some(6) => "called".to_string(),
        Some(3) => "completed".to_string(),
        _ => "pending".to_string(),
    };

    let p1_score = slot0
        .and_then(|sl| sl.standing.as_ref())
        .and_then(|st| st.stats.as_ref())
        .and_then(|st| st.score.as_ref())
        .and_then(|sc| sc.value.clone())
        .unwrap_or(Value::Null);

    let p2_score = slot1
        .and_then(|sl| sl.standing.as_ref())
        .and_then(|st| st.stats.as_ref())
        .and_then(|st| st.score.as_ref())
        .and_then(|sc| sc.value.clone())
        .unwrap_or(Value::Null);

    let player1 = p1_participant.map(|p1| BracketPlayer {
        id: p1.id.to_string(),
        gamertag: p1.gamer_tag.clone(),
        team: p1.prefix.clone(),
        score: Some(p1_score),
        partner: p1_partner,
    });

    let player2 = p2_participant.map(|p2| BracketPlayer {
        id: p2.id.to_string(),
        gamertag: p2.gamer_tag.clone(),
        team: p2.prefix.clone(),
        score: Some(p2_score),
        partner: p2_partner,
    });

    let mut resolved_winner_id = None;
    if let Some(ref wid) = s.winner_id {
        let wid_str = wid.to_string();
        if !wid_str.is_empty() {
            if let (Some(entrant0), Some(p1)) =
                (slot0.and_then(|sl| sl.entrant.as_ref()), p1_participant)
            {
                if entrant0.id.to_string() == wid_str {
                    resolved_winner_id = Some(p1.id.to_string());
                }
            }

            if resolved_winner_id.is_none() {
                if let (Some(entrant1), Some(p2)) =
                    (slot1.and_then(|sl| sl.entrant.as_ref()), p2_participant)
                {
                    if entrant1.id.to_string() == wid_str {
                        resolved_winner_id = Some(p2.id.to_string());
                    }
                }
            }

            if resolved_winner_id.is_none() {
                resolved_winner_id = Some(wid_str);
            }
        }
    }

    let identifier = s
        .identifier
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string);
    let station_name = format_station_name(s.station.as_ref());
    let stream_name = s
        .stream
        .as_ref()
        .and_then(|st| st.stream_name.as_deref())
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string);

    BracketSet {
        id: s.id.to_string(),
        full_round_text: s.full_round_text.clone().unwrap_or_default(),
        round: s.round.unwrap_or(0),
        state,
        player1,
        player2,
        winner_id: resolved_winner_id,
        identifier,
        station_name,
        stream_name,
        completed_at: None,
    }
}

pub fn map_stream_queue_set(s: &StartGGStreamQueueSetNode) -> StreamQueueSet {
    let slot0 = s.slots.first();
    let slot1 = s.slots.get(1);

    let p1_entrant = slot0.and_then(|sl| sl.entrant.as_ref());
    let p2_entrant = slot1.and_then(|sl| sl.entrant.as_ref());
    let p1_participant = p1_entrant.and_then(|e| e.participants.first());
    let p2_participant = p2_entrant.and_then(|e| e.participants.first());
    let p1_partner = p1_entrant
        .and_then(|e| e.participants.get(1))
        .map(|p| BracketPartner {
            id: p.id.to_string(),
            gamertag: p.gamer_tag.clone(),
            team: p.prefix.clone(),
        });
    let p2_partner = p2_entrant
        .and_then(|e| e.participants.get(1))
        .map(|p| BracketPartner {
            id: p.id.to_string(),
            gamertag: p.gamer_tag.clone(),
            team: p.prefix.clone(),
        });

    let player1 = p1_participant.map(|p1| BracketPlayer {
        id: p1.id.to_string(),
        gamertag: p1.gamer_tag.clone(),
        team: p1.prefix.clone(),
        score: None,
        partner: p1_partner,
    });

    let player2 = p2_participant.map(|p2| BracketPlayer {
        id: p2.id.to_string(),
        gamertag: p2.gamer_tag.clone(),
        team: p2.prefix.clone(),
        score: None,
        partner: p2_partner,
    });

    let state = match s.state {
        Some(2) => Some("in_progress".to_string()),
        Some(6) => Some("called".to_string()),
        Some(3) => Some("completed".to_string()),
        _ => Some("pending".to_string()),
    };

    StreamQueueSet {
        id: s.id.to_string(),
        full_round_text: s.full_round_text.clone().unwrap_or_default(),
        identifier: s.identifier.clone().unwrap_or_default(),
        event: StreamQueueEvent {
            id: s
                .event
                .as_ref()
                .and_then(|e| e.id.as_ref())
                .map(|id| id.to_string())
                .unwrap_or_default(),
            name: s
                .event
                .as_ref()
                .and_then(|e| e.name.clone())
                .unwrap_or_default(),
        },
        player1,
        player2,
        station_name: format_station_name(s.station.as_ref()),
        state,
    }
}

pub fn map_standing(node: &StartGGStandingNode) -> Option<BracketStanding> {
    let entrant = node.entrant.as_ref()?;
    let name = entrant.name.as_deref().unwrap_or("");
    if name.is_empty() {
        return None;
    }

    Some(BracketStanding {
        placement: node.placement.unwrap_or(0),
        entrant_id: entrant.id.to_string(),
        entrant_name: name.to_string(),
        is_placement_resolved: None,
        wins: None,
        losses: None,
        seed: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn map_set_extracts_second_participant_as_partner_when_present() {
        let node: StartGGSetNode = serde_json::from_value(json!({
            "id": 9001,
            "fullRoundText": "Winners Semifinal",
            "round": 2,
            "state": 2,
            "slots": [
                {
                    "entrant": {
                        "id": 100,
                        "participants": [
                            { "id": 1, "gamerTag": "Eipols", "prefix": "MEIGA" },
                            { "id": 2, "gamerTag": "Pandipipas", "prefix": "MEIGA" }
                        ]
                    },
                    "standing": { "stats": { "score": { "value": 2 } } }
                },
                {
                    "entrant": {
                        "id": 200,
                        "participants": [
                            { "id": 3, "gamerTag": "Skarr", "prefix": "MEIGA" }
                        ]
                    },
                    "standing": { "stats": { "score": { "value": 1 } } }
                }
            ]
        }))
        .unwrap();

        let mapped = map_set(&node);
        let p1 = mapped.player1.unwrap();
        assert_eq!(p1.gamertag, "Eipols");
        assert_eq!(
            p1.partner,
            Some(BracketPartner {
                id: "2".to_string(),
                gamertag: "Pandipipas".to_string(),
                team: Some("MEIGA".to_string()),
            })
        );
        let p2 = mapped.player2.unwrap();
        assert_eq!(p2.gamertag, "Skarr");
        assert_eq!(p2.partner, None);
    }
}
