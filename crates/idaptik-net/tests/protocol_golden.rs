//! Golden fixtures for the Idris 2 protocol contract (#286,
//! `verification/idris/protocol/Protocol.idr`). The values pinned here
//! are the same values the model states; if either side drifts, one
//! of the two gates goes red. The Elixir side is Burble's: no Elixir
//! is duplicated here, and its conformance evidence is Burble's gate
//! plus the two-seat session checks.

use idaptik_core::Command;
use idaptik_net::envelope::{
    COMMIT_TAG, DIGEST_TAG, HELLO_TAG, Hello, NET_PROTO, RESYNC_TAG, Role, decode_command,
    encode_command,
};

#[test]
fn control_vocabulary_matches_the_contract() {
    assert_eq!(HELLO_TAG, "net:hello");
    assert_eq!(COMMIT_TAG, "net:commit");
    assert_eq!(DIGEST_TAG, "net:digest");
    assert_eq!(RESYNC_TAG, "net:resync");
    assert_eq!(NET_PROTO, 2, "supportedProtos = [2] in the model");
}

#[test]
fn golden_hello_matches_the_contract() {
    // goldenHello in Protocol.idr: infiltrator, seed 123456, proto 2,
    // difficulty "standard", full motion, 3600 ticks, live (0 commands).
    let hello = Hello {
        event: HELLO_TAG.into(),
        proto: NET_PROTO,
        role: Role::Infiltrator,
        seed: 123456,
        difficulty: "standard".into(),
        reduced_motion: false,
        max_ticks: 3600,
        scenario: None,
        supervised: false,
        commands: 0,
        rejoin: false,
        rejoin_request: None,
        lobby_nonce: None,
    };
    let json = serde_json::to_value(&hello).unwrap();
    assert_eq!(json["event"], "net:hello");
    assert_eq!(json["proto"], 2);
    assert_eq!(json["role"], "infiltrator");
    assert_eq!(json["seed"], 123456);
    assert_eq!(json["difficulty"], "standard");
    assert_eq!(json["max_ticks"], 3600);
    // Compatibility: same run, other seat, rejoining -- compatible.
    let peer = Hello {
        role: Role::Hacker,
        rejoin: true,
        ..hello.clone()
    };
    assert!(hello.compatible_with(&peer));
    // A v1 seat is refused by the version gate (acceptedIsCurrent).
    let v1 = Hello {
        proto: 1,
        ..hello.clone()
    };
    assert!(
        !hello.compatible_with(&v1),
        "proto mismatch refuses pairing"
    );
    // A different seed is a different game.
    let other_seed = Hello {
        seed: 999,
        ..hello.clone()
    };
    assert!(!hello.compatible_with(&other_seed));
}

#[test]
fn golden_envelope_seq_and_at_round_trip() {
    // goldenEnvelope in Protocol.idr: seq 1, scheduled at tick 30.
    let wire = encode_command(&Command::Jump, 1, 30).unwrap();
    assert_eq!(wire["seq"], 1);
    assert_eq!(wire["at"], 30);
    // The relay strips `seq` before relaying; `at` survives and is
    // required on decode.
    let mut relayed = wire.clone();
    relayed.as_object_mut().unwrap().remove("seq");
    let (at, cmd) = decode_command(&relayed).unwrap();
    assert_eq!(at, 30);
    assert_eq!(cmd, Command::Jump);
    // No schedule is a protocol error, not a guess.
    let mut unscheduled = relayed.clone();
    unscheduled.as_object_mut().unwrap().remove("at");
    assert!(decode_command(&unscheduled).is_err());
}
