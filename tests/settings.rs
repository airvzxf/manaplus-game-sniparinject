//! The settings know every packet of the map server, with its right size.

use sniparinject::{Event, Settings, parse_packets};

/// The ID and the size of the packets with a fixed size.
const NODE: &[(u16, usize)] = &[
    (0x72, 19),
    (0x7d, 2),
    (0x7e, 6),
    (0x85, 5),
    (0x89, 7),
    (0x90, 7),
    (0x94, 6),
    (0x9b, 5),
    (0x9f, 6),
    (0xa2, 6),
    (0xa7, 8),
    (0xa9, 6),
    (0xab, 4),
    (0xb2, 3),
    (0xb8, 7),
    (0xb9, 6),
    (0xbb, 5),
    (0xbf, 3),
    (0xc5, 7),
    (0xe4, 6),
    (0xe6, 3),
    (0xe8, 8),
    (0xeb, 2),
    (0xed, 2),
    (0xef, 2),
    (0xf3, 8),
    (0xf5, 8),
    (0xf7, 2),
    (0xf9, 26),
    (0xfc, 6),
    (0xff, 10),
    (0x100, 2),
    (0x102, 6),
    (0x103, 30),
    (0x112, 4),
    (0x118, 2),
    (0x143, 10),
    (0x146, 6),
    (0x18a, 4),
    (0x210, 2),
    (0x7530, 2),
    (0x7532, 2),
];
const HOST: &[(u16, usize)] = &[
    (0x81, 3),
    (0x73, 11),
    (0x78, 54),
    (0x7b, 60),
    (0x7c, 41),
    (0x7f, 6),
    (0x80, 7),
    (0x87, 12),
    (0x88, 10),
    (0x8a, 29),
    (0x91, 22),
    (0x92, 28),
    (0x95, 30),
    (0x98, 3),
    (0x9c, 9),
    (0x9d, 17),
    (0x9e, 17),
    (0xa0, 23),
    (0xa1, 6),
    (0xa8, 7),
    (0xaa, 7),
    (0xac, 7),
    (0xaf, 6),
    (0xb0, 8),
    (0xb1, 8),
    (0xb3, 3),
    (0xb5, 6),
    (0xb6, 6),
    (0xbc, 6),
    (0xbd, 44),
    (0xbe, 5),
    (0xc0, 7),
    (0xc4, 6),
    (0xca, 3),
    (0xcb, 3),
    (0xcd, 6),
    (0xe5, 26),
    (0xe7, 3),
    (0xe9, 19),
    (0xec, 3),
    (0xee, 2),
    (0xf0, 3),
    (0xf2, 6),
    (0xf4, 21),
    (0xf6, 8),
    (0xf8, 2),
    (0xfa, 3),
    (0xfd, 27),
    (0xfe, 30),
    (0x101, 6),
    (0x105, 31),
    (0x106, 10),
    (0x107, 10),
    (0x10e, 11),
    (0x110, 10),
    (0x119, 13),
    (0x139, 16),
    (0x13a, 4),
    (0x13b, 4),
    (0x13c, 4),
    (0x141, 14),
    (0x142, 6),
    (0x148, 8),
    (0x18b, 4),
    (0x195, 102),
    (0x196, 9),
    (0x199, 4),
    (0x19a, 14),
    (0x19b, 10),
    (0x1b1, 7),
    (0x1c8, 13),
    (0x1d4, 6),
    (0x1d7, 11),
    (0x1d8, 54),
    (0x1d9, 53),
    (0x1da, 60),
    (0x1de, 33),
    (0x20c, 10),
    (0x212, 16),
    (0x214, 8),
    (0x226, 10),
    (0x231, 34),
    (0x232, 10),
    (0x233, 14),
    (0x7531, 10),
];

/// The ID, the size of the head and the size of one item of the packets with
/// a variable size.
const NODE_LISTS: &[(u16, usize, usize)] = &[
    (0x8c, 4, 1),
    (0x96, 28, 1),
    (0xc8, 4, 4),
    (0xc9, 4, 4),
    (0x108, 4, 1),
    (0x1d5, 8, 1),
];
const HOST_LISTS: &[(u16, usize, usize)] = &[
    (0x8d, 8, 1),
    (0x8e, 4, 1),
    (0x97, 28, 1),
    (0x9a, 4, 1),
    (0xa4, 4, 20),
    (0xa6, 4, 20),
    (0xb4, 8, 1),
    (0xb7, 8, 1),
    (0xc6, 4, 11),
    (0xc7, 4, 10),
    (0xfb, 28, 46),
    (0x109, 8, 1),
    (0x10f, 4, 37),
    (0x1ee, 4, 18),
    (0x1f0, 4, 18),
    (0x211, 4, 31),
    (0x215, 4, 6),
    (0x225, 14, 1),
    (0x227, 4, 1),
    (0x228, 10, 1),
    (0x229, 5, 1),
    (0x230, 4, 1),
];

/// Checks that the bytes are one known packet, with nothing left.
fn check(settings: &Settings, host: bool, data: &[u8]) {
    let id = u16::from_le_bytes([data[0], data[1]]);
    let parsed = parse_packets(settings, host, data);
    assert!(parsed.error.is_none(), "{id:#x}: {:?}", parsed.error);
    assert_eq!(parsed.events.len(), 1, "{id:#x}");
    assert!(matches!(parsed.events[0], Event::Packet(_)), "{id:#x}");
}

#[test]
fn every_packet_of_the_map_server_has_its_size() {
    let settings = Settings::load(concat!(env!("CARGO_MANIFEST_DIR"), "/src/settings.yml"))
        .expect("the settings load");
    for (host, packets, lists) in [(false, NODE, NODE_LISTS), (true, HOST, HOST_LISTS)] {
        for &(id, size) in packets {
            let mut data = vec![0; size];
            data[..2].copy_from_slice(&id.to_le_bytes());
            check(&settings, host, &data);
        }
        for &(id, head, item) in lists {
            let mut data = vec![0; head + 2 * item];
            let length = u16::try_from(data.len()).expect("a short packet");
            data[..2].copy_from_slice(&id.to_le_bytes());
            data[2..4].copy_from_slice(&length.to_le_bytes());
            check(&settings, host, &data);
        }
    }
}
