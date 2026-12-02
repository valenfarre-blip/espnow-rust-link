#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]
// imports:
use embassy_executor::Spawner; // starts tasks
use esp_hal::clock::CpuClock;
use esp_hal::timer::timg::TimerGroup; // hardware timer on the chip

use esp_hal::gpio::{Level, Output, OutputConfig}; // import for gpio
use esp_println::println;

use esp_radio::esp_now::{EspNowWifiInterface, PeerInfo};

const PMK: [u8; 16] = *b"demo-pmk-1234567";
const LMK: [u8; 16] = *b"demo-lmk-7654321";
const PEER_MAC: [u8; 6] = [0x08, 0xb6, 0x1f, 0xb8, 0xb9, 0x2c]; // the OTHER board's MAC

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    println!("{}", info);
    loop {}
}

extern crate alloc; // creates heap types like growable lists; WiFi driver needs them

// This creates a default app-descriptor required by the esp-idf bootloader.
// For more information see: <https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/system/app_image_format.html#application-description>
esp_bootloader_esp_idf::esp_app_desc!();

#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]
#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! { // async means main can pause at .await and let other things run; spawner is the tool for starting more tasks
    // generator version: 2.0.0
    // generator parameters: -o esp32 -o alloc -o unstable-hal -o embassy -o wifi

    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 98768); // sets aside about 98 KB of ram as heap; reclaimed means it reuses memory the bootloader needed in startup

    let timg0 = TimerGroup::new(peripherals.TIMG0); // for .await, Embassy needs a hardware timer and a software interrupt
    esp_rtos::start(timg0.timer0, peripherals.FROM_CPU_INTR0);

    let wifi_controller =
        esp_radio::wifi::WifiController::new(peripherals.WIFI, Default::default()) // radio is moved into the controller; standard settings
            .expect("Failed to initialize Wi-Fi controller"); // opens Result and crashes with this message if Err
    let _wifi_interface = esp_radio::wifi::Interface::station(); // radio is set up as a station: device connects to a network; ESP-NOW runs on top of station mode

    // TODO: Spawn some tasks
    let _ = spawner;

    let mut led = Output::new(peripherals.GPIO2, Level::Low, OutputConfig::default()); // move GPIO2 into led
    let mut esp_now = wifi_controller.esp_now();
    println!("my MAC: {}", esp_hal::efuse::interface_mac_address(esp_hal::efuse::InterfaceMacAddress::Station));

    esp_now.set_pmk(&PMK).expect("set_pmk failed");
    esp_now.add_peer(PeerInfo {
        interface: EspNowWifiInterface::Station,
        peer_address: PEER_MAC,
        lmk: Some(LMK),
        channel: None,
        encrypt: true,
    }).expect("add_peer failed");

    let mut last_seq: Option<u32> = None;   // before the loop: nothing yet
    let mut dropped = 0;
    let mut last_session: Option<u32> = None;
    let mut restarts: u32 = 0;

    loop {
        let packet = esp_now.receive_async().await;
        if packet.info.src_address != PEER_MAC { continue; }

        let bytes: [u8; 8] = match packet.data().try_into() {
            Ok(b) => b,             // 8 bytes: give them to bytes
            Err(_) => continue,     // wrong size: skip to next packet
        };
        
        let session = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let seq = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);

        if last_session.is_some() && last_session != Some(session) {
            restarts += 1;
            last_seq = None;
        }
        last_session = Some(session);

        if let Some(last) = last_seq {
            // only runs if there IS a previous seq; do the gap math here
            let gap = seq.wrapping_sub(last);
            if gap == 0 { continue; } // same packet twice: skip it
            dropped += gap - 1;
        }
        last_seq = Some(seq);                    // remember this one for next time

        led.toggle();
        println!("got seq {} | dropped {} | restarts {}", seq, dropped, restarts);
    }

    // for inspiration have a look at the examples at https://github.com/esp-rs/esp-hal/tree/esp-hal-v1.2.2/examples
}
