# Mana Plus - Game

> **For educational purposes.** This project is for learning how network
> protocols work. Use it only with your own computers, servers and accounts, or
> with the permission of their owners, and follow the rules of the game.

> **It only works because this game does not encrypt its connection.** ManaPlus
> and its server send plain packets. Most other games would need to decrypt
> every packet, and encrypt it again to change it. Without the source code of
> the game or access to the server, that can be almost impossible.

[![Watch the video: I can see everything this game says][video-image]][video-link]

Intercept and read the network packets to find information about the game, but
it could be useful for any network sniffer. This project is work in progress.
Refer to the [To-Do's][todo] list to check what is done and what is coming.

## Run it

Install the `sniparinject` command, version 2 or newer: its [read me
file][sniparinject-install] tells how. Then get the settings of the game:

```bash
git clone https://github.com/airvzxf/manaplus-game-sniparinject.git
cd manaplus-game-sniparinject || exit 123
sniparinject --check src/settings.yml
```

## Usage

The settings, needs to set the network interface which could get by the
command `ip addr` or `ls -1 /sys/class/net`. The next two are the host IP and
its port, in our case we will use the game IP and port. You could use this
command `lsof -i` to show all the process which has connection to the network,
check the column `NAME` to review the connection
`manaplus   5563 wolf ... MSIGT73EVR7RF:55238->52.174.196.146:5122
(ESTABLISHED)`. Also, another command is
`sudo netstat -nap | grep -i NAME_OF_GAME_PROCESS`.

`./src/settings.yml`

```yaml
Network:
  interface: enp4s0

Server:
  protocol: tcp
  ip: 52.174.196.146
  port: 5122
```

`protocol` is optional, it could be `tcp` (default) or `udp`.

`src/settings.yml` has a `Proxy` section, so it runs as a proxy (see below). To
sniff the network, make a copy without the `Proxy` and `Inject` sections:

```bash
# Sniffing a network interface needs root permissions.
sudo sniparinject sniff-settings.yml
```

### Without root: from a capture file

Record the game with `tshark` (it does not need root when your user is in the
`wireshark` group), then parse the capture with `Network.offline` in the copy
without the `Proxy` section. A relative path is relative to the settings file.

```bash
tshark -i enp4s0 -f 'tcp port 5122' -w src/capture.pcapng
```

```yaml
Network:
  offline: capture.pcapng
```

The game does not encrypt its traffic, so a capture can hold your account
data: keep it out of the repository (`*.pcap` and `*.pcapng` are ignored).

### Proxy: read and inject packets

`settings.yml` has a `Proxy` section, so the `sniparinject` command runs as a
proxy between ManaPlus and the server: it parses the packets of both
directions and sends a packet when you press a key combination of the
`Inject` section. The script adds an iptables rule that redirects your game
connections to the proxy, runs the proxy as root so it can read the
keyboard, and removes the rule when you stop it with Ctrl+C.

```bash
./src/script/run-proxy.bash
```

Start ManaPlus after the proxy. The keys in `settings.yml`:

| Keys          | Packet                       |
|---------------|------------------------------|
| `rightctrl+1` | `0x89` player action: sit    |
| `rightctrl+2` | `0x89` player action: stand  |

Every line, with the date and time, is also written to `src/packets.log`
(`Display.log_file`).

### Rust crate: the state of the game

The crate of this repository follows the game from the packets that the
proxy reads: where the character is, its HP, and the monsters and the items
in sight. `World` gets the events of a [sniparinject][sniparinject-github]
`Hook`.

```bash
cargo test
```

`hunt-squirrels` runs the proxy of a settings file and hunts squirrels with
the character that connects through it: it walks to them, attacks them and
picks up what they drop. It only runs when `Server.ip` is a loopback address,
so it needs a server of your own. It sits down to rest with low HP, goes back
to where it found squirrels when there are none in sight, and ends when the
character dies or after some minutes (10 by default).

`local-settings.yml` is a copy of the current `src/settings.yml` with the
`Server` of your own. Make it again when that file changes: with an old copy,
without the `Speed` of the monsters, the recipe sees no squirrels and shows no
error.

```bash
cargo run --release --bin hunt-squirrels -- local-settings.yml 5
```

With `--map` and the `.wlk` file of the map where the character is, from the
`world/map/data` folder of the server, it walks around the walls by short legs,
and explores the map when there are no squirrels in sight. The files of the
other maps are read from the same folder when the character warps.

With ManaPlus, the map server does not tell the first map: if the character is
on a wall of the file, the hunt warns and goes on without the walls, but it can
not notice every wrong map. Without ManaPlus (see below), it always knows the
map.

```bash
cargo run --release --bin hunt-squirrels -- --map data/011-1.wlk local-settings.yml 5
```

With an account file, it plays without ManaPlus and without the proxy: it logs
in (ports 6901 and 6122 of 127.0.0.1), enters the map server of `Server` with
the first character, and hunts. The file is YAML or JSON with `user` and
`password`; keep it out of the repository. The hunt ends with an error when the
server sends a packet that the settings do not know.

```bash
cargo run --release --bin hunt-squirrels -- local-settings.yml 5 account.json
```

### Example

[![asciicast][ascii-mana-image]][ascii-mana-link]

This is the original recording, from 2021: the Python version of SniParInject,
written by hand and without artificial intelligence.

## Settings

Looking for add, modify or remove parse rules. It does not need to modify any
file in the source code. It has the `./src/settings.yml` file which is able to
add, modify or remove any rule, please refer to the file in this project to
understand in deep.

The settings file is little complex, the better documentation is in the
`sniparinject` [official read me file][sniparinject-github].

Enjoy!


[todo]: ./TODO.md

[sniparinject-install]: https://github.com/airvzxf/sniparinject/blob/main/README.md#run-it

[video-image]: https://img.youtube.com/vi/nect82AEQdc/maxresdefault.jpg

[video-link]: https://youtu.be/nect82AEQdc

[ascii-mana-image]: docs/images/asciinema-mana-plus.png

[ascii-mana-link]: https://asciinema.org/a/R0mxcmrpWHzX96NDJyc7kyTDB

[sniparinject-github]: https://github.com/airvzxf/sniparinject/blob/main/README.md#settings
