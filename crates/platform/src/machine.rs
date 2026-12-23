//! Facts about the computer, for benchmark logs. Nothing in here says whose
//! computer it is.

/// Where the computer's power comes from. Laptops slow down on battery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    PluggedIn,
    Battery,
    Unknown,
}

/// The processor's name, as its maker wrote it into the chip.
pub fn processor_name() -> String {
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::__cpuid;

        // Asks the processor itself. The name is 48 letters long, spread over
        // three answers of four numbers each.
        const NAME: std::ops::RangeInclusive<u32> = 0x8000_0002..=0x8000_0004;
        if __cpuid(0x8000_0000).eax >= *NAME.end() {
            let letters: Vec<u8> = NAME
                .map(__cpuid)
                .flat_map(|part| [part.eax, part.ebx, part.ecx, part.edx])
                .flat_map(u32::to_le_bytes)
                .take_while(|letter| *letter != 0)
                .collect();
            return String::from_utf8_lossy(&letters).trim().to_owned();
        }
    }
    "unknown".to_owned()
}

#[cfg(windows)]
pub fn power() -> Power {
    /// `SYSTEM_POWER_STATUS` in the Windows documentation.
    #[repr(C)]
    #[derive(Default)]
    struct Status {
        ac_line: u8,
        battery_flag: u8,
        battery_percent: u8,
        saver: u8,
        battery_seconds: u32,
        battery_full_seconds: u32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetSystemPowerStatus(status: *mut Status) -> i32;
    }

    let mut status = Status::default();
    // SAFETY: the function is declared as Windows documents it, and `Status` has
    // the documented fields, sizes and order. The pointer is to a live local
    // variable that nothing else uses, and Windows doesn't keep it.
    let succeeded = unsafe { GetSystemPowerStatus(&mut status) } != 0;
    match status.ac_line {
        0 if succeeded => Power::Battery,
        1 if succeeded => Power::PluggedIn,
        _ => Power::Unknown,
    }
}

#[cfg(not(windows))]
pub fn power() -> Power {
    // Linux lists chargers and batteries as folders with small text files.
    let Ok(supplies) = std::fs::read_dir("/sys/class/power_supply") else {
        return Power::Unknown;
    };
    let mut power = Power::Unknown;
    for supply in supplies.flatten() {
        let read = |file| std::fs::read_to_string(supply.path().join(file)).unwrap_or_default();
        if read("type").trim() == "Battery" {
            continue;
        }
        match read("online").trim() {
            "1" => return Power::PluggedIn,
            "0" => power = Power::Battery,
            _ => {}
        }
    }
    power
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_arch = "x86_64")]
    fn processor_has_a_readable_name() {
        let name = processor_name();
        assert!(name.len() > 3 && name != "unknown", "{name:?}");
        assert!(name.chars().all(|letter| !letter.is_control()), "{name:?}");
    }

    #[test]
    #[cfg(windows)]
    fn windows_knows_where_its_power_comes_from() {
        assert_ne!(power(), Power::Unknown);
    }
}
