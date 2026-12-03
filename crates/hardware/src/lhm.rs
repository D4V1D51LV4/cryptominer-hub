//! Leitura de temperatura pelo servidor web local do LibreHardwareMonitor
//! (Options > Remote Web Server > Run; porta padrão 8085, endpoint /data.json).
//! As versões 0.9.x não publicam mais os sensores via WMI.
//!
//! Só consulta 127.0.0.1, com tempo limite curto; nada é enviado para fora do computador.

use serde_json::Value;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

pub const DEFAULT_PORT: u16 = 8085;

fn http_get_local(port: u16, path: &str) -> Option<String> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_millis(400)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    s.set_write_timeout(Some(Duration::from_secs(1))).ok()?;
    write!(s, "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nAccept: application/json\r\n\r\n").ok()?;
    let mut buf = Vec::new();
    let _ = s.take(8 * 1024 * 1024).read_to_end(&mut buf);
    let text = String::from_utf8_lossy(&buf).to_string();
    let (head, body) = text.split_once("\r\n\r\n")?;
    if !head.starts_with("HTTP/1.1 200") && !head.starts_with("HTTP/1.0 200") {
        return None;
    }
    if head.to_ascii_lowercase().contains("transfer-encoding: chunked") {
        return Some(dechunk(body));
    }
    Some(body.to_string())
}

fn dechunk(body: &str) -> String {
    let mut out = String::new();
    let mut rest = body;
    while let Some((size_line, after)) = rest.split_once("\r\n") {
        let size = usize::from_str_radix(size_line.trim().split(';').next().unwrap_or("0"), 16).unwrap_or(0);
        if size == 0 || after.len() < size {
            break;
        }
        out.push_str(&after[..size]);
        rest = after[size..].trim_start_matches("\r\n");
    }
    out
}

/// "52,0 °C" / "52.0 °C" -> 52.0
pub fn parse_celsius(v: &str) -> Option<f32> {
    let num: String = v.chars().take_while(|c| c.is_ascii_digit() || *c == ',' || *c == '.' || *c == '-').collect();
    let t = num.replace(',', ".").parse::<f32>().ok()?;
    (t > 0.0 && t < 130.0).then_some(t)
}

struct Found {
    text: String,
    value: f32,
}

/// Percorre a árvore do data.json procurando sensores de temperatura dentro de nós de CPU.
fn walk(node: &Value, in_cpu: bool, out: &mut Vec<Found>) {
    let text = node["Text"].as_str().unwrap_or_default();
    let sensor_id = node["SensorId"].as_str().unwrap_or_default();
    let image = node["ImageURL"].as_str().unwrap_or_default();
    let cpu_here = in_cpu || image.contains("cpu") || sensor_id.contains("cpu") || text.to_lowercase().contains("cpu");
    let is_temp = node["Type"].as_str() == Some("Temperature") || sensor_id.contains("/temperature/");
    if cpu_here && is_temp {
        if let Some(v) = node["Value"].as_str().and_then(parse_celsius) {
            out.push(Found { text: text.to_string(), value: v });
        }
    }
    if let Some(ch) = node["Children"].as_array() {
        for c in ch {
            walk(c, cpu_here, out);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CpuTemp {
    pub celsius: f32,
    pub sensor: String,
    /// Limite do fabricante (TjMax), calculado por "temperatura do núcleo + distância até TjMax".
    pub tjmax: Option<f32>,
}

/// TjMax informado indiretamente pelos sensores Intel "CPU Core #n Distance to TjMax".
fn tjmax(found: &[Found]) -> Option<f32> {
    let mut best: Option<f32> = None;
    for d in found.iter().filter(|f| f.text.ends_with("Distance to TjMax")) {
        let core = d.text.trim_end_matches(" Distance to TjMax");
        if let Some(t) = found.iter().find(|f| f.text == core) {
            let v = t.value + d.value;
            if (70.0..=115.0).contains(&v) {
                best = Some(best.map_or(v, |b: f32| b.max(v)));
            }
        }
    }
    best
}

/// Escolhe o sensor mais representativo da CPU a partir do JSON do LibreHardwareMonitor.
pub fn pick_cpu_temperature(json: &str) -> Option<CpuTemp> {
    let v: Value = serde_json::from_str(json).ok()?;
    let mut all = vec![];
    walk(&v, false, &mut all);
    let tj = tjmax(&all);
    let found: Vec<&Found> = all.iter().filter(|f| !f.text.contains("Distance to TjMax")).collect();
    let pick = ["CPU Package", "Core (Tctl/Tdie)", "Core Average", "Core Max"]
        .iter()
        .find_map(|want| found.iter().find(|f| f.text == *want).copied())
        .or_else(|| found.iter().copied().max_by(|a, b| a.value.total_cmp(&b.value)))?;
    Some(CpuTemp { celsius: pick.value, sensor: pick.text.clone(), tjmax: tj })
}

pub fn cpu_temperature(port: u16) -> Option<CpuTemp> {
    let body = http_get_local(port, "/data.json")?;
    pick_cpu_temperature(&body).map(|mut c| {
        c.sensor = format!("LibreHardwareMonitor (servidor local :{port}, {})", c.sensor);
        c
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"id":0,"Text":"Sensor","Children":[{"id":1,"Text":"PC","Children":[
        {"id":2,"Text":"11th Gen Intel Core i5-1135G7","ImageURL":"images_icon/cpu.png","Children":[
          {"id":3,"Text":"Temperatures","ImageURL":"images_icon/temperature.png","Children":[
            {"id":4,"Text":"CPU Core #1","Value":"61,0 °C","Type":"Temperature","SensorId":"/intelcpu/0/temperature/0","Children":[]},
            {"id":5,"Text":"CPU Package","Value":"64,0 °C","Type":"Temperature","SensorId":"/intelcpu/0/temperature/4","Children":[]},
            {"id":9,"Text":"CPU Core #1 Distance to TjMax","Value":"39,0 °C","Type":"Temperature","SensorId":"/intelcpu/0/temperature/7","Children":[]}
          ]}]},
        {"id":6,"Text":"Samsung SSD","ImageURL":"images_icon/hdd.png","Children":[
          {"id":7,"Text":"Temperatures","Children":[{"id":8,"Text":"Temperature","Value":"41,0 °C","Type":"Temperature","SensorId":"/nvme/0/temperature/0","Children":[]}]}]}
      ]}]}"#;

    #[test]
    fn picks_cpu_package_and_ignores_disk() {
        let c = pick_cpu_temperature(SAMPLE).unwrap();
        assert_eq!(c.sensor, "CPU Package");
        assert!((c.celsius - 64.0).abs() < 0.01);
        // 61 °C no núcleo 1 + 39 °C de distância = TjMax 100 °C (limite Intel)
        assert_eq!(c.tjmax, Some(100.0));
    }

    #[test]
    fn parses_both_decimal_marks() {
        assert_eq!(parse_celsius("52,5 °C"), Some(52.5));
        assert_eq!(parse_celsius("52.5 °C"), Some(52.5));
        assert_eq!(parse_celsius("-"), None);
    }

    #[test]
    fn chunked_bodies() {
        assert_eq!(dechunk("4\r\nabcd\r\n2\r\nef\r\n0\r\n\r\n"), "abcdef");
    }

    #[test]
    fn no_server_returns_none_fast() {
        let t = std::time::Instant::now();
        assert!(cpu_temperature(1).is_none());
        assert!(t.elapsed() < Duration::from_secs(2));
    }
}
