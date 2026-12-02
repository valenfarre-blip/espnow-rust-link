# Encrypted ESP-NOW Link in Embedded Rust

This is an encrypted link between two ESP32 boards--a transmitter and a receiver--that sends data while accounting for errors like dropped packets.
I built it to learn how Rust can be used to send data via ESP-NOW, similarly to what I had already done with C/C++.

## Hardware
- Two ESP32-WROOM dev boards
- An LED + 220 Ω resistor on GPIO2 of each board

## How it works
- Each packet contains 8 bytes: a 4-byte session ID to check for resets, and a 4-byte sequence number to check for dropped packets, both in little-endian byte order
- To count dropped packets, I used wrapping_sub to avoid inaccurate results when the sequence count resets back to 0 after reaching the maximum value
- To detect restarts, the transmitter ESP32 gets a randomized session ID each startup; if the session ID changes, the receiver knows to count it as a restart
- The messages are encrypted, requiring each ESP32 to know the other's MAC address and share the same PMK/LMK keys

## Testing
One way I tested the programs was by checking the serial monitor.
The transmitter prints sequence number and send errors, while the receiver prints sequence number, dropped packets, and restarts.
I compared sequence numbers, and made sure the receiver counted a restart when I powered the sender off and on.
I also used the LEDs to test the programs.
When the transmitter sends a message, its LED toggles, and when the receiver receives a message, it toggles its own LED, so I compared the flashing of the two LEDs.
I also made sure the encryption works by ensuring the messages don't send when the PMK/LMK keys don't match.

## Build and flash
Prerequisites (espup, espflash), then the commands:
```
cd tx
cargo run --release
```
Set each board's PEER_MAC to the other board's MAC address.

## Security note
The keys are fake demo keys. Real keys never belong in source code.

## What I learned
From this project I learned the basic syntax of Rust, how things like variable declaration differ from languages like C, and the logic behind accounting for communication errors in my programs.
