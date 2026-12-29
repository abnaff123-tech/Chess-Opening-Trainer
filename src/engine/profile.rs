use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize, Debug)]
pub enum Profile {
    #[default]
    Auto,
    Low,
    Balanced,
    Maximum,
}

impl Profile {
    pub const ALL: [Profile; 4] = [Profile::Auto, Profile::Low, Profile::Balanced, Profile::Maximum];

    pub fn name(self) -> &'static str {
        match self {
            Profile::Auto => "Auto",
            Profile::Low => "Low-end PC",
            Profile::Balanced => "Balanced",
            Profile::Maximum => "Maximum",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub threads: u32,
    pub hash_mb: u32,
    pub live_depth: u8,
    pub review_depth: u8,
    pub pgn_cap: usize,
}

pub fn settings(profile: Profile, cores: u32, memory: u64) -> Settings {
    // "4 GB" machines report slightly more or less than 4 GiB.
    const LOW_MEMORY: u64 = 4_500_000_000;
    let profile = match profile {
        Profile::Auto if cores <= 4 || memory <= LOW_MEMORY => Profile::Low,
        Profile::Auto if cores <= 8 => Profile::Balanced,
        Profile::Auto => Profile::Maximum,
        other => other,
    };
    let (threads, hash_mb, live_depth, review_depth, pgn_cap) = match profile {
        Profile::Low => (1, 16, 16, 14, 500),
        Profile::Balanced => ((cores / 2).clamp(1, 4), 64, 20, 18, 2000),
        _ => (cores.saturating_sub(1).clamp(1, 8), 256, 24, 20, 3000),
    };
    Settings { threads, hash_mb, live_depth, review_depth, pgn_cap }
}

pub fn detect(profile: Profile) -> Settings {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get() as u32);
    // Unknown memory counts as plenty, so the core count decides.
    let memory = sysinfo::System::new().map_or(u64::MAX, |mut system| {
        system.refresh_memory();
        system.total_memory()
    });
    settings(profile, cores, memory)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_picks_by_hardware() {
        let gib = 1 << 30;
        assert_eq!(settings(Profile::Auto, 4, 16 * gib).threads, 1);
        assert_eq!(settings(Profile::Auto, 16, 4 * gib).review_depth, 14);
        assert_eq!(settings(Profile::Auto, 8, 16 * gib).threads, 4);
        assert_eq!(settings(Profile::Auto, 16, 32 * gib).threads, 8);
    }
}
