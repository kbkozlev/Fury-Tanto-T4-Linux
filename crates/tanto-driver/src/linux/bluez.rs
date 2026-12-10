use serde_json::Value;
use std::process::Command;

const DEVICE: &str = "org.bluez.Device1";
const BATTERY: &str = "org.bluez.Battery1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BluetoothDevice {
    pub connected: bool,
    pub battery_percent: Option<u8>,
}

/// Read only BlueZ's existing inventory. Never scan, connect or use vendor GATT.
pub fn discover_bluetooth() -> Result<Vec<BluetoothDevice>, String> {
    let output = Command::new("busctl")
        .args([
            "--system",
            "--timeout=4s",
            "--json=short",
            "call",
            "org.bluez",
            "/",
            "org.freedesktop.DBus.ObjectManager",
            "GetManagedObjects",
        ])
        .output()
        .map_err(|error| format!("Could not run busctl: {error}"))?;
    if !output.status.success() {
        // BlueZ error text and object paths may contain Bluetooth addresses.
        return Err("BlueZ inventory is unavailable on the system bus.".into());
    }
    let message: Value = serde_json::from_slice(&output.stdout)
        .map_err(|_| "BlueZ returned an invalid object inventory.")?;
    parse_inventory(&message)
}

fn parse_inventory(message: &Value) -> Result<Vec<BluetoothDevice>, String> {
    let objects = message["data"][0]
        .as_object()
        .filter(|_| message["type"] == "a{oa{sa{sv}}}")
        .ok_or("BlueZ returned an invalid object inventory.")?;
    let devices = objects
        .values()
        .filter_map(|object| {
            let properties = &object[DEVICE];
            if properties["Paired"]["data"] != true {
                return None;
            }
            let modalias = properties["Modalias"]["data"]
                .as_str()
                .unwrap_or("")
                .to_ascii_lowercase();
            let name = properties["Name"]["data"]
                .as_str()
                .unwrap_or("")
                .to_ascii_lowercase();
            if !matches_modalias(&modalias) && !matches_name(&name) {
                return None;
            }
            let connected = properties["Connected"]["data"] == true;
            let battery_percent = object[BATTERY]["Percentage"]["data"]
                .as_u64()
                .filter(|&value| connected && value <= 100)
                .map(|value| value as u8);
            Some(BluetoothDevice {
                connected,
                battery_percent,
            })
        })
        .collect();
    Ok(devices)
}

fn matches_modalias(value: &str) -> bool {
    let Some((bus, id)) = value.split_once(':') else {
        return false;
    };
    if !matches!(bus, "usb" | "bluetooth") {
        return false;
    }
    ["v1d57p3005d", "v1d57p3006d"].iter().any(|prefix| {
        id.strip_prefix(prefix).is_some_and(|version| {
            version.len() == 4 && version.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
    })
}

fn matches_name(value: &str) -> bool {
    let words: Vec<_> = value
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    words.contains(&"tantot4") || words.windows(2).any(|pair| pair == ["tanto", "t4"])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_list_paired_matches_and_only_show_live_battery() {
        let message = json!({"type": "a{oa{sa{sv}}}", "data": [{
            "/test/1": {
                DEVICE: {"Paired":{"data":true}, "Connected":{"data":true}, "Name":{"data":"Fury Tanto-T4"}},
                BATTERY: {"Percentage":{"data":82}}
            },
            "/test/2": {
                DEVICE: {"Paired":{"data":true}, "Connected":{"data":false}, "Modalias":{"data":"usb:v1D57p3005d0100"}},
                BATTERY: {"Percentage":{"data":60}}
            },
            "/test/3": { DEVICE: {"Paired":{"data":false}, "Name":{"data":"Tanto T4"}} },
            "/test/4": { DEVICE: {"Paired":{"data":true}, "Name":{"data":"Other device"}} }
        }]});
        assert_eq!(
            parse_inventory(&message).unwrap(),
            [
                BluetoothDevice {
                    connected: true,
                    battery_percent: Some(82)
                },
                BluetoothDevice {
                    connected: false,
                    battery_percent: None
                },
            ]
        );
    }
}
