use super::*;
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};

const IDLE: Duration = Duration::from_secs(15 * 60);
const WINDOW: Duration = Duration::from_secs(300);
const TRUST_SECONDS: u64 = 30 * 86400;

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[derive(serde::Serialize, Deserialize)]
pub(super) struct Device {
    hash: String,
    expires: Option<u64>,
    #[serde(skip, default = "Instant::now")]
    last: Instant,
    #[serde(skip)]
    pub seq: u64,
    #[serde(skip)]
    pub files: u8,
    #[serde(skip)]
    pub challenge: Option<(String, Instant)>,
}
impl Device {
    fn active(&self) -> bool {
        self.expires
            .map_or_else(|| self.last.elapsed() < IDLE, |t| now() < t)
    }
    pub fn advance(&mut self, seq: u64) -> Result<(), Code> {
        if seq <= self.seq {
            return Err(Code::CONFLICT);
        }
        self.seq = seq;
        Ok(())
    }
    pub fn arm(&mut self) -> String {
        let id = URL_SAFE_NO_PAD.encode(random::<16>());
        self.challenge = Some((id.clone(), Instant::now()));
        id
    }
    pub fn confirm(&mut self, id: &str) -> Result<(), Code> {
        match self.challenge.take() {
            Some((value, start)) if value == id && start.elapsed() < Duration::from_secs(20) => {
                Ok(())
            }
            _ => Err(Code::CONFLICT),
        }
    }
}
fn digest(token: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(token.as_bytes()))
}
pub(super) struct Pairing {
    devices: Vec<Device>,
    path: Option<PathBuf>,
    pin: String,
    attempts: u8,
    since: Instant,
}
impl Pairing {
    pub fn new(path: Option<PathBuf>) -> anyhow::Result<Self> {
        let mut devices: Vec<Device> = match &path {
            Some(p) if p.exists() => serde_json::from_slice(&std::fs::read(p)?)?,
            _ => vec![],
        };
        devices.retain(|d| d.expires.is_some() && d.active());
        let mut p = Self {
            devices,
            path,
            pin: String::new(),
            attempts: 0,
            since: Instant::now(),
        };
        p.rotate();
        Ok(p)
    }
    fn save(&self) -> Result<(), Code> {
        if let Some(path) = &self.path {
            let trusted: Vec<_> = self
                .devices
                .iter()
                .filter(|d| d.expires.is_some())
                .collect();
            let json = serde_json::to_vec(&trusted).map_err(|_| Code::INTERNAL_SERVER_ERROR)?;
            std::fs::write(path, json).map_err(|_| Code::INTERNAL_SERVER_ERROR)?;
        }
        Ok(())
    }
    fn rotate(&mut self) {
        self.since = Instant::now();
        self.attempts = 0;
        if self.devices.len() >= 2 {
            self.pin.clear();
            return;
        }
        loop {
            let next = format!("{:08}", u64::from_le_bytes(random()) % 100_000_000);
            if next != self.pin {
                self.pin = next;
                break;
            }
        }
        eprintln!("BörüAI • Eşleşme kodu (5 dakika): {}", self.pin);
    }
    pub fn tick(&mut self) {
        self.devices.retain(Device::active);
        if self.devices.len() < 2 && (self.pin.is_empty() || self.since.elapsed() >= WINDOW) {
            self.rotate();
        }
    }
    pub fn pair(&mut self, code: &str, remember: bool) -> Result<String, Code> {
        if self.pin.is_empty() || self.since.elapsed() >= WINDOW || self.attempts >= 5 {
            return Err(Code::LOCKED);
        }
        self.attempts += 1;
        if code != self.pin {
            return Err(Code::FORBIDDEN);
        }
        let token = URL_SAFE_NO_PAD.encode(random::<32>());
        let expires = (remember && self.path.is_some()).then(|| now() + TRUST_SECONDS);
        self.devices.push(Device {
            hash: digest(&token),
            expires,
            last: Instant::now(),
            seq: 0,
            files: 0,
            challenge: None,
        });
        if expires.is_some()
            && let Err(e) = self.save()
        {
            self.devices.pop();
            return Err(e);
        }
        self.rotate();
        Ok(token)
    }
    pub fn authorize(&mut self, token: &str) -> Result<&mut Device, Code> {
        let hash = digest(token);
        let device = self
            .devices
            .iter_mut()
            .find(|d| d.hash == hash && d.active())
            .ok_or(Code::UNAUTHORIZED)?;
        device.last = Instant::now();
        Ok(device)
    }
    pub fn disconnect(&mut self, token: &str) -> Result<(), Code> {
        let hash = digest(token);
        let index = self
            .devices
            .iter()
            .position(|d| d.hash == hash)
            .ok_or(Code::UNAUTHORIZED)?;
        let removed = self.devices.remove(index);
        if removed.expires.is_some()
            && let Err(e) = self.save()
        {
            self.devices.push(removed);
            return Err(e);
        }
        self.rotate();
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_devices_independent_replay_logout_and_power_challenge() {
        let mut p = Pairing::new(None).unwrap();
        let pin = p.pin.clone();
        let a = p.pair(&pin, false).unwrap();
        assert_eq!(p.pair(&pin, false), Err(Code::FORBIDDEN));
        let b = p.pair(&p.pin.clone(), false).unwrap();
        assert_eq!(p.pair("", false), Err(Code::LOCKED));
        let d = p.authorize(&a).unwrap();
        d.advance(3).unwrap();
        assert_eq!(d.advance(3), Err(Code::CONFLICT));
        let id = d.arm();
        let second = p.authorize(&b).unwrap();
        second.advance(1).unwrap();
        assert!(second.confirm(&id).is_err());
        let first = p.authorize(&a).unwrap();
        first.confirm(&id).unwrap();
        assert!(first.confirm(&id).is_err());
        let stale = first.arm();
        first.challenge.as_mut().unwrap().1 -= Duration::from_secs(21);
        assert!(first.confirm(&stale).is_err());
        p.disconnect(&a).unwrap();
        assert!(p.authorize(&a).is_err());
        p.authorize(&b).unwrap().last -= IDLE;
        assert!(p.authorize(&b).is_err());
    }
    #[test]
    fn locked_and_expired_codes() {
        let mut p = Pairing::new(None).unwrap();
        for _ in 0..5 {
            assert_eq!(p.pair("bad", false), Err(Code::FORBIDDEN));
        }
        assert_eq!(p.pair(&p.pin.clone(), false), Err(Code::LOCKED));
        p.rotate();
        p.since -= WINDOW;
        assert_eq!(p.pair(&p.pin.clone(), false), Err(Code::LOCKED));
    }
    #[test]
    fn only_trusted_hash_survives_restart() {
        let path = std::env::temp_dir().join(boruai_core::Uuid::new_v4().to_string());
        let reopen = || Pairing::new(Some(path.clone())).unwrap();
        let mut p = reopen();
        let a = p.pair(&p.pin.clone(), true).unwrap();
        let b = p.pair(&p.pin.clone(), false).unwrap();
        assert!(!std::fs::read_to_string(&path).unwrap().contains(&a));
        let mut p = reopen();
        assert!(p.authorize(&b).is_err());
        p.authorize(&a).unwrap();
        p.disconnect(&a).unwrap();
        assert!(reopen().authorize(&a).is_err());
        std::fs::remove_file(path).unwrap();
    }
}
