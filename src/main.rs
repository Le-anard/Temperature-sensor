use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::hal::prelude::Peripherals;
use esp_idf_svc::http::client::{Configuration as HttpConfig, EspHttpConnection};
use esp_idf_svc::nvs::EspDefaultNvsPartition;
use esp_idf_svc::wifi::{AuthMethod, BlockingWifi, ClientConfiguration, Configuration, EspWifi};
use embedded_svc::http::client::Client;
use std::thread::sleep;
use std::time::Duration;
use esp_idf_svc::io::Write;

// --- CONFIGURATION ---
const WIFI_SSID: &str = "Wokwi-GUEST";
const WIFI_PASS: &str = ""; 

// Your specific ThingsBoard server and device token
const THINGSBOARD_HOST: &str = "http://eu.thingsboard.cloud"; 
const THINGSBOARD_TOKEN: &str = "X22XezH1CWolTi5wYLNX"; 

fn main() -> anyhow::Result<()> {
    // Required initialization
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();

    let peripherals = Peripherals::take().unwrap();
    let sys_loop = EspSystemEventLoop::take()?;
    let nvs = EspDefaultNvsPartition::take()?;

    // 1. Initialize Wi-Fi
    log::info!("Connecting to Wi-Fi...");
    let mut wifi = BlockingWifi::wrap(
        EspWifi::new(peripherals.modem, sys_loop.clone(), Some(nvs))?,
        sys_loop,
    )?;

    wifi.set_configuration(&Configuration::Client(ClientConfiguration {
        ssid: WIFI_SSID.try_into().unwrap(),
        password: WIFI_PASS.try_into().unwrap(),
        auth_method: AuthMethod::None, // Wokwi-GUEST is an open network
        ..Default::default()
    }))?;
    
    wifi.start()?;
    wifi.connect()?;
    wifi.wait_netif_up()?;
    log::info!("Wi-Fi Connected!");

    // The exact URL built from your curl command
    let url = format!("{}/api/v1/{}/telemetry", THINGSBOARD_HOST, THINGSBOARD_TOKEN);

    // 3. Counter Simulation (10 to 20 and back)
    let mut temperature = 10;
    let mut counting_up = true;

    // OUTER LOOP: Controls the changing of the temperature
    loop {
        log::info!("*** TARGET TEMPERATURE CHANGED TO: {} ***", temperature);

        // INNER LOOP: Maintains the current temperature for 180 seconds
        // It runs 18 times, sleeping 10 seconds each time (18 * 10s = 180s)
        for i in 1..=18 {
            log::info!("Maintaining Temp at {}. (Transmission {} of 18 before changing)", temperature, i);

            // Create JSON payload
            let payload = format!(r#"{{"temperature": {}}}"#, temperature);

            // Initialize HTTP Client
            let connection = EspHttpConnection::new(&HttpConfig {
                use_global_ca_store: true,
                crt_bundle_attach: Some(esp_idf_svc::sys::esp_crt_bundle_attach),
                ..Default::default()
            });

            match connection {
                Ok(conn) => {
                    let mut client = Client::wrap(conn);
                    
                    let content_length = payload.len() as u64;
                    let headers = [
                        ("Content-Type", "application/json"),
                        ("Content-Length", &content_length.to_string()),
                    ];
                    
                    match client.post(&url, &headers) {
                        Ok(mut request) => {
                            let _ = request.write_all(payload.as_bytes());
                            match request.submit() {
                                Ok(response) => log::info!("Data sent successfully! Status Code: {}", response.status()),
                                Err(e) => log::error!("Failed to submit request: {:?}", e),
                            }
                        }
                        Err(e) => log::error!("Failed to create request: {:?}", e),
                    }
                }
                Err(e) => log::error!("Failed to create HTTP connection: {:?}", e),
            }

            // Wait 10 seconds before sending the exact same temperature again
            sleep(Duration::from_secs(10)); 
        }

        // After 180 seconds of maintaining, calculate the NEXT temperature
        if counting_up {
            temperature += 1;
            if temperature >= 20 {
                counting_up = false;
            }
        } else {
            temperature -= 1;
            if temperature <= 10 {
                counting_up = true;
            }
        }
    }
}