# buzz_in
A rust project for bauzzin buttons and quiz app

## Rust workspace

The root workspace contains `button_controller`, `game_show_pi`, `messages`, and
`test-buzz-in-server`, with a shared `Cargo.lock` and `target` directory.
Run `cargo check` or `cargo test` from this folder for the host crates.

Build the RP2040 firmware from its directory so Cargo uses its embedded target
configuration and nightly toolchain:

```sh
cd button_controller
cargo build
```

## Connections
| Color|Funtion|GPIO|Type|Wire color|
|---|---|---:|---|---|
|Red|Button|2|In, pull up|yellow|
|Red|LED|10|Out|brown|
|Green|Button|3|In, pull up|yellow|
|Green|LED|11|Out|brown|
|Blue|Button|4|In, pull up|yellow|
|Blue|LED|12|Out|brown|
|Yellow|Button|5|In, pull up|yellow|
|Yellow|LED|13|Out|brown|
|White|Button|6|In, pull up|yellow|
|White|LED|14|Out|brown|
|Reset|Button|7|In, pull Up|(yellow)|
|Order|RGB led|16|Out, Pio-ws2812|(green)|
GND - green and white wires in th eBuzzer cables

## Connectors for buzzers 
3.5 mm earphone plug and socket

