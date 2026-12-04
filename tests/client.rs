//! The login of the client, with servers that answer as the real ones.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::thread::{self, JoinHandle};

use sniparinject::Settings;
use sniparinject_game_manaplus::{Client, Point, Servers};

/// A server that waits for each request, and then sends its answer.
fn server(steps: Vec<(Vec<u8>, Vec<u8>)>) -> (SocketAddr, JoinHandle<TcpStream>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = listener.local_addr().expect("an address");
    let thread = thread::spawn(move || {
        let (mut client, _) = listener.accept().expect("a client");
        for (request, answer) in steps {
            let mut received = vec![0; request.len()];
            client.read_exact(&mut received).expect("a request");
            assert_eq!(received, request);
            client.write_all(&answer).expect("the client reads");
        }
        client
    });
    (address, thread)
}

fn settings() -> Settings {
    Settings::load(concat!(env!("CARGO_MANIFEST_DIR"), "/src/settings.yml"))
        .expect("the settings load")
}

/// The request of the account login for `user` and `pass`.
fn account_login() -> Vec<u8> {
    let mut packet = vec![0x64, 0, 6, 0, 0, 0];
    for text in ["user", "pass"] {
        packet.extend(text.bytes().chain([0; 20]));
    }
    packet.push(0);
    packet
}

#[test]
fn client_enters_the_map() {
    // The packet, its length, then the session, the account and the second
    // session: 1, 2 and 3. The last byte is the sex.
    let mut keys = vec![0x69, 0, 47, 0, 1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0];
    keys.resize(46, 0);
    keys.push(1);
    let (login, _login) = server(vec![(account_login(), keys)]);

    let hello = vec![0x65, 0, 2, 0, 0, 0, 1, 0, 0, 0, 3, 0, 0, 0, 6, 0, 1];
    // The account, then an empty list of characters.
    let list = vec![2, 0, 0, 0, 0x6b, 0, 4, 0];
    let mut chosen = vec![0x71, 0, 4, 0, 0, 0];
    chosen.extend(b"011-1.gat");
    chosen.resize(28, 0);
    let (character, _character) = server(vec![(hello, list), (vec![0x66, 0, 0], chosen)]);

    let mut enter = vec![0x72, 0, 2, 0, 0, 0, 4, 0, 0, 0, 1, 0, 0, 0];
    enter.extend([0, 0, 0, 0, 1]);
    // The map login header, then the place (60, 62) in two parts.
    let accepted = vec![0, 0x80, 4, 0, 0x73, 0, 0, 0, 0, 0, 0x0f];
    let rest = vec![0x03, 0xe0, 5, 5];
    let (map, map_thread) = server(vec![(enter, accepted)]);

    let servers = Servers {
        login,
        character,
        map,
    };
    let mut client = Client::login(settings(), servers, "user", "pass").expect("the login works");
    let mut server = map_thread.join().expect("the map server works");
    let world = client.look().expect("the packet is not complete");
    assert_eq!(world.player.id, Some(2));
    assert_eq!(world.player.position, None);
    assert_eq!(world.map.as_deref(), Some("011-1.gat"));

    server.write_all(&rest).expect("the client reads");
    let world = client.look().expect("the packet is complete");
    assert_eq!(world.player.position, Some(Point { x: 60, y: 62 }));
    let mut loaded = [0; 2];
    server.read_exact(&mut loaded).expect("the map is loaded");
    assert_eq!(loaded, [0x7d, 0]);

    drop(server);
    let error = client.look().expect_err("the connection ended");
    assert!(error.contains("closed"), "{error}");
}

#[test]
fn refused_login_is_an_error() {
    let (login, _login) = server(vec![(account_login(), vec![0x6a, 0, 1])]);
    let servers = Servers {
        login,
        character: login,
        map: login,
    };
    let error = Client::login(settings(), servers, "user", "pass").expect_err("a refusal");
    assert!(error.contains("0x6a, code 1"), "{error}");
}

#[test]
fn client_only_plays_on_this_computer() {
    let local = SocketAddr::from(([127, 0, 0, 1], 1));
    let servers = Servers {
        login: local,
        character: local,
        map: SocketAddr::from(([192, 0, 2, 1], 5122)),
    };
    let error = Client::login(settings(), servers, "user", "pass").expect_err("a refusal");
    assert!(error.contains("not on this computer"), "{error}");
}
