pub const RECENT_TOURNAMENTS_QUERY: &str = r#"
  query RecentTournaments($perPage: Int!) {
    currentUser {
      tournaments(query: { perPage: $perPage, filter: { tournamentView: "admin" } }) {
        nodes {
          id
          name
          slug
          startAt
          endAt
        }
      }
    }
  }
"#;

pub const TOURNAMENT_PARTICIPANTS_QUERY: &str = r#"
  query TournamentParticipants($slug: String!, $page: Int!, $perPage: Int!) {
    tournament(slug: $slug) {
      participants(query: { page: $page, perPage: $perPage }) {
        pageInfo {
          totalPages
        }
        nodes {
          id
          gamerTag
          prefix
          user {
            id
            slug
            name
            location {
              country
            }
            authorizations {
              type
              externalUsername
            }
            images {
              type
              url
            }
          }
        }
      }
    }
  }
"#;

pub const TOURNAMENT_EVENTS_QUERY: &str = r#"
  query TournamentEvents($slug: String!) {
    tournament(slug: $slug) {
      events {
        id
        name
      }
    }
  }
"#;

pub const EVENT_PHASES_QUERY: &str = r#"
  query EventPhases($eventId: ID!) {
    event(id: $eventId) {
      phases {
        id
        name
      }
    }
  }
"#;

pub const PHASE_GROUPS_QUERY: &str = r#"
  query PhaseGroups($phaseId: ID!) {
    phase(id: $phaseId) {
      phaseGroups {
        nodes {
          id
          displayIdentifier
        }
      }
    }
  }
"#;

pub const GROUP_SETS_QUERY: &str = r#"
  query GroupSets($phaseGroupId: ID!, $page: Int!) {
    phaseGroup(id: $phaseGroupId) {
      sets(page: $page, perPage: 50) {
        pageInfo {
          totalPages
        }
        nodes {
          id
          identifier
          winnerId
          fullRoundText
          round
          state
          station {
            id
            number
          }
          stream {
            id
            streamName
            streamSource
          }
          slots {
            entrant {
              id
              participants {
                id
                gamerTag
                prefix
              }
            }
            standing {
              stats {
                score {
                  value
                }
              }
            }
          }
        }
      }
    }
  }
"#;

pub const GET_SET_FOR_REPORT_QUERY: &str = r#"
  query GetSetForReport($setId: ID!) {
    set(id: $setId) {
      slots {
        entrant {
          id
          participants { id }
        }
      }
    }
  }
"#;

pub const REPORT_SET_MUTATION: &str = r#"
  mutation ReportSet($setId: ID!, $winnerId: ID, $isDQ: Boolean, $gameData: [BracketSetGameDataInput]) {
    reportBracketSet(setId: $setId, winnerId: $winnerId, isDQ: $isDQ, gameData: $gameData) {
      id
      state
    }
  }
"#;

pub const STREAM_QUEUE_QUERY: &str = r#"
  query TournamentStreamQueue($slug: String!) {
    tournament(slug: $slug) {
      streamQueue {
        stream {
          id
          streamName
          streamSource
        }
        sets {
          id
          fullRoundText
          identifier
          round
          state
          station {
            id
            number
          }
          event {
            id
            name
          }
          slots {
            entrant {
              id
              participants {
                id
                gamerTag
                prefix
              }
            }
            standing {
              stats {
                score {
                  value
                }
              }
            }
          }
        }
      }
    }
  }
"#;

pub const EVENT_STANDINGS_QUERY: &str = r#"
  query EventStandings($eventId: ID!, $page: Int!, $perPage: Int!) {
    event(id: $eventId) {
      standings(query: { page: $page, perPage: $perPage }) {
        pageInfo {
          totalPages
        }
        nodes {
          id
          placement
          entrant {
            id
            name
          }
        }
      }
    }
  }
"#;

pub const RESET_SET_MUTATION: &str = r#"
  mutation ResetSet($setId: ID!) {
    resetSet(setId: $setId) {
      id
      state
    }
  }
"#;

pub const MARK_SET_IN_PROGRESS_MUTATION: &str = r#"
  mutation MarkSetInProgress($setId: ID!) {
    markSetInProgress(setId: $setId) {
      id
      state
    }
  }
"#;

pub const TOURNAMENT_STATIONS_QUERY: &str = r#"
  query TournamentStations($slug: String!, $page: Int!, $perPage: Int!) {
    tournament(slug: $slug) {
      stations(page: $page, perPage: $perPage) {
        pageInfo {
          totalPages
        }
        nodes {
          id
          number
        }
      }
    }
  }
"#;

pub const ASSIGN_STATION_MUTATION: &str = r#"
  mutation AssignStation($setId: ID!, $stationId: ID!) {
    assignStation(setId: $setId, stationId: $stationId) {
      id
      station {
        id
        number
      }
    }
  }
"#;

pub const MARK_SET_CALLED_MUTATION: &str = r#"
  mutation MarkSetCalled($setId: ID!) {
    markSetCalled(setId: $setId) {
      id
      state
    }
  }
"#;

pub const TOURNAMENT_DETAILS_QUERY: &str = r#"
  query TournamentDetails($slug: String!) {
    tournament(slug: $slug) {
      id
      name
      slug
      url
      numAttendees
      state
      startAt
      endAt
      streams {
        id
        streamName
        streamSource
      }
    }
  }
"#;

pub const ASSIGN_STREAM_MUTATION: &str = r#"
  mutation AssignStream($setId: ID!, $streamId: ID!) {
    assignStream(setId: $setId, streamId: $streamId) {
      id
      stream {
        id
        streamName
        streamSource
      }
    }
  }
"#;

pub const PHASE_SEEDS_QUERY: &str = r#"
  query PhaseSeeds($phaseId: ID!, $page: Int!, $perPage: Int!) {
    phase(id: $phaseId) {
      id
      name
      numSeeds
      seeds(query: { page: $page, perPage: $perPage }) {
        pageInfo {
          totalPages
        }
        nodes {
          id
          seedNum
          entrant {
            id
            name
            participants {
              id
              gamerTag
              prefix
            }
          }
        }
      }
    }
  }
"#;

pub const UPDATE_PHASE_SEEDING_MUTATION: &str = r#"
  mutation UpdatePhaseSeeding($phaseId: ID!, $seedMapping: [UpdatePhaseSeedInfo]!) {
    updatePhaseSeeding(phaseId: $phaseId, seedMapping: $seedMapping) {
      id
    }
  }
"#;

pub const UPSERT_STATION_MUTATION: &str = r#"
  mutation UpsertStation($tournamentId: ID!, $fields: StationUpsertInput!) {
    upsertStation(tournamentId: $tournamentId, fields: $fields) {
      id
      number
    }
  }
"#;

pub const DELETE_STATION_MUTATION: &str = r#"
  mutation DeleteStation($stationId: ID!) {
    deleteStation(stationId: $stationId)
  }
"#;

pub const USER_BY_SLUG_QUERY: &str = r#"
  query UserBySlug($slug: String!) {
    user(slug: $slug) {
      id
      slug
      name
      location {
        country
      }
      authorizations {
        type
        externalUsername
      }
      images {
        type
        url
      }
      player {
        id
        gamerTag
        prefix
      }
    }
  }
"#;

pub const PLAYER_BY_ID_QUERY: &str = r#"
  query PlayerById($id: ID!) {
    player(id: $id) {
      id
      gamerTag
      prefix
      user {
        id
        slug
        name
        location {
          country
        }
        authorizations {
          type
          externalUsername
        }
        images {
          type
          url
        }
      }
    }
  }
"#;

pub const SEARCH_TOURNAMENT_PARTICIPANTS_QUERY: &str = r#"
  query SearchTournamentParticipants($slug: String!, $search: String!) {
    tournament(slug: $slug) {
      participants(
        query: {
          page: 1
          perPage: 10
          filter: {
            search: {
              fieldsToSearch: ["gamerTag", "prefix"]
              searchString: $search
            }
          }
        }
      ) {
        nodes {
          id
          gamerTag
          prefix
          user {
            id
            slug
            name
            location {
              country
            }
            authorizations {
              type
              externalUsername
            }
            images {
              type
              url
            }
          }
        }
      }
    }
  }
"#;

pub const ADMIN_TOURNAMENTS_HISTORY_QUERY: &str = r#"
  query AdminTournamentsHistory($page: Int!, $perPage: Int!) {
    currentUser {
      tournaments(query: { page: $page, perPage: $perPage, filter: { tournamentView: "admin" } }) {
        pageInfo {
          totalPages
        }
        nodes {
          id
          name
          slug
          url
          startAt
          endAt
          state
          numAttendees
          events {
            id
            name
            numEntrants
            state
            videogame {
              name
            }
          }
        }
      }
    }
  }
"#;

pub const HISTORY_EVENT_STANDINGS_QUERY: &str = r#"
  query HistoryEventStandings($eventId: ID!, $page: Int!, $perPage: Int!) {
    event(id: $eventId) {
      standings(query: { page: $page, perPage: $perPage }) {
        pageInfo {
          totalPages
        }
        nodes {
          placement
          entrant {
            id
            name
            initialSeedNum
            participants {
              id
              gamerTag
              prefix
              player {
                id
              }
              user {
                id
                slug
              }
            }
          }
        }
      }
    }
  }
"#;

pub const HISTORY_EVENT_SETS_QUERY: &str = r#"
  query HistoryEventSets($eventId: ID!, $page: Int!, $perPage: Int!) {
    event(id: $eventId) {
      sets(page: $page, perPage: $perPage, filters: { state: [3] }) {
        pageInfo {
          totalPages
        }
        nodes {
          id
          fullRoundText
          round
          winnerId
          completedAt
          slots {
            entrant {
              id
              name
              participants {
                id
                gamerTag
                prefix
              }
            }
            standing {
              stats {
                score {
                  value
                }
              }
            }
          }
        }
      }
    }
  }
"#;
