//! `openactuation probe`, for working out an unsupported keyboard's protocol.

use hidapi::HidApi;
use openactuation_core::error::{Error, Result};
use std::io::Write;
use std::time::{Duration, Instant};

pub fn probe(vendor_id: u16, product_id: u16, seconds: u64, out: &mut dyn Write) -> Result<()> {
    let io = |e: std::io::Error| Error::Device(e.to_string());
    let api = HidApi::new().map_err(|e| crate::hid::opening(&e))?;
    let infos: Vec<_> = api
        .device_list()
        .filter(|d| (d.vendor_id(), d.product_id()) == (vendor_id, product_id))
        .collect();
    if infos.is_empty() {
        return Err(Error::NotFound);
    }
    writeln!(
        out,
        "{} {:04x}:{:04x}",
        infos[0].product_string().unwrap_or("?"),
        vendor_id,
        product_id
    )
    .map_err(io)?;
    writeln!(out, "  #  interface  usage page  usage  path").map_err(io)?;
    for (i, d) in infos.iter().enumerate() {
        writeln!(
            out,
            "{i:>3}  {:>9}  {:>#10x}  {:>#5x}  {}",
            d.interface_number(),
            d.usage_page(),
            d.usage(),
            d.path().to_string_lossy()
        )
        .map_err(io)?;
    }

    // keyboard and mouse collections are usually held by the OS and fail to open
    let mut open = Vec::new();
    for path in crate::hid::paths(&api, vendor_id, product_id, crate::hid::Filter::default()) {
        let i = infos
            .iter()
            .position(|d| d.path() == path.as_c_str())
            .unwrap_or(0);
        match crate::hid::open(&api, &path) {
            Ok(dev) => open.push((i, dev)),
            Err(e) => writeln!(out, "  #{i}: cannot open ({e})").map_err(io)?,
        }
    }
    writeln!(out, "\nreading reports for {seconds} s; press keys slowly:").map_err(io)?;
    let until = Instant::now() + Duration::from_secs(seconds);
    let mut buf = [0u8; 256];
    while Instant::now() < until {
        let mut idle = true;
        for (i, dev) in &open {
            if let Ok(n) = dev.read_timeout(&mut buf, 0) {
                if n > 0 {
                    idle = false;
                    let hex: Vec<String> = buf[..n].iter().map(|b| format!("{b:02x}")).collect();
                    writeln!(out, "  #{i}: {}", hex.join(" ")).map_err(io)?;
                }
            }
        }
        if idle {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    Ok(())
}
