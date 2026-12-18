use std::{
    io::{BufRead, BufReader, ErrorKind},
    time::Duration,
};

use crate::errors::TclabError;
use TclabError::*;
use serialport::{ClearBuffer, SerialPort, SerialPortType};

/// (vendor ID, product ID) pairs for boards a TCLab may be built on.
pub(crate) const TCLAB_USB_IDS: &[(u16, u16)] = &[
    (0x2341, 0x8036), // Arduino Leonardo
    (0x2A03, 0x8036), // Arduino Leonardo (older "arduino.org" version)
    (0x2341, 0x0043), // Arduino Uno R3
    (0x2341, 0x0001), // Arduino Uno (original)
    (0x1A86, 0x7523), // Clone boards with the CH340 USB chip
    (0x0403, 0x6001), // Clone boards with the FTDI USB chip
];

const VER_ATTEMPTS: u32 = 5;
const VER_RETRY_DELAY: Duration = Duration::from_millis(500);

pub struct TclabBuilder {
    port: Option<String>,
    timeout: std::time::Duration,
}

impl Default for TclabBuilder {
    fn default() -> Self {
        Self {
            port: None,
            timeout: Duration::from_secs(2),
        }
    }
}

impl TclabBuilder {
    pub fn port(mut self, name: &str) -> Self {
        self.port = Some(name.into());
        self
    }
    pub fn timeout(mut self, t: std::time::Duration) -> Self {
        self.timeout = t;
        self
    }
    pub fn open(self) -> Result<Tclab, TclabError> {
        let name = match self.port {
            Some(n) => n,
            None => Tclab::find_port()?,
        };

        log::debug!("Opening {name}...");
        let mut port = serialport::new(&name, 115_200)
            .timeout(self.timeout)
            .open()?;

        // Safety sleep, drop startup text
        std::thread::sleep(std::time::Duration::from_millis(100));
        port.clear(ClearBuffer::Input)?;
        let mut port = BufReader::new(port);

        // Ask "what are you?" until the board answers or we run out of tries
        for attempt in 1..=VER_ATTEMPTS {
            let mut line = String::new();
            port.get_mut().write_all(b"VER\n")?;
            match port.read_line(&mut line) {
                Ok(_) if line.contains("TCLab") => {
                    log::info!("Connected to {name}: {}", line.trim());
                    return Ok(Tclab { port });
                }
                Ok(_) => {
                    // Answered, but not like a TCLab: wrong device, no point retrying
                    return Err(TclabError::NotATclab(line));
                }
                Err(e) if e.kind() == ErrorKind::TimedOut => {
                    log::debug!("No reply to VER (attempt {attempt}/{VER_ATTEMPTS})");
                    std::thread::sleep(VER_RETRY_DELAY);
                }
                Err(e) => return Err(e.into()),
            }
        }

        Err(TclabError::NoResponse(name))
    }
}

pub struct Tclab {
    port: BufReader<Box<dyn SerialPort>>,
}

impl Tclab {
    pub fn builder() -> TclabBuilder {
        TclabBuilder::default()
    }

    pub fn new() -> Result<Self, TclabError> {
        Self::builder().open()
    }

    fn query(&mut self, cmd: &str) -> Result<f64, TclabError> {
        self.port
            .get_mut()
            .write_all(format!("{cmd}\n").as_bytes())?;
        let mut line = String::new();
        self.port.read_line(&mut line)?;
        line.trim().parse().map_err(|_| TclabError::BadReply(line))
    }

    // Getters: read the sensors and current heater power
    pub fn t1(&mut self) -> Result<f64, TclabError> {
        self.query("T1")
    }
    pub fn t2(&mut self) -> Result<f64, TclabError> {
        self.query("T2")
    }
    pub fn heater1(&mut self) -> Result<f64, TclabError> {
        self.query("R1")
    }
    pub fn heater2(&mut self) -> Result<f64, TclabError> {
        self.query("R2")
    }

    // Setters: return the value the board actually applied
    pub fn set_heater1(&mut self, pct: f64) -> Result<f64, TclabError> {
        self.query(&format!("Q1 {}", pct.clamp(0.0, 100.0)))
    }
    pub fn set_heater2(&mut self, pct: f64) -> Result<f64, TclabError> {
        self.query(&format!("Q2 {}", pct.clamp(0.0, 100.0)))
    }
    pub fn set_led(&mut self, pct: f64) -> Result<f64, TclabError> {
        self.query(&format!("LED {}", pct.clamp(0.0, 100.0)))
    }

    pub fn off(&mut self) -> Result<(), TclabError> {
        self.set_heater1(0.0)?;
        self.set_heater2(0.0)?;
        Ok(())
    }

    pub(crate) fn find_port() -> Result<String, TclabError> {
        let ports = serialport::available_ports()?;
        for p in &ports {
            if let SerialPortType::UsbPort(info) = &p.port_type {
                // BE WEARY TO SEE IF LIST IS CORRECT!
                if TCLAB_USB_IDS.contains(&(info.vid, info.pid))
                    && !p.port_name.starts_with("/dev/tty.")
                {
                    log::debug!("Found valid port: {:?}", p);
                    return Ok(p.port_name.clone());
                }
            }
        }

        log::error!("Failed to find port! Ports: {:?}", ports);
        Err(TclabNotFound)
    }
}

// To be safe!
impl Drop for Tclab {
    fn drop(&mut self) {
        if let Err(e) = self.off() {
            log::error!("Failed to turn heaters off: {e}");
        }
        if let Err(e) = self.port.get_mut().clear(ClearBuffer::All) {
            log::error!("Failed to clear serial port buffer: {e}");
        }
    }
}
